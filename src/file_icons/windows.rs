//! All Shell and GDI work is confined to a single COM apartment. The UI only
//! touches a bounded cache and a nonblocking queue, even for slow icon handlers.
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::num::NonZeroUsize;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use futures_channel::mpsc::unbounded;
use gpui_kit::{App, EntityId, Global, RenderImage, Window};
use lru::LruCache;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

use super::{model::Source, shell};
const MAX_PENDING: usize = 96;
// Leave room for a full global search (up to 1,000 hits) and the visible panes.
const CACHE_SIZE: usize = 1536;

#[derive(Clone, Hash, PartialEq, Eq)]
struct Key {
    source: Source,
    pixels: i32,
}

struct Cached {
    image: Option<Arc<RenderImage>>,
    expires: Instant,
}

struct Cache {
    entries: LruCache<Key, Cached>,
    pending: HashMap<Key, HashSet<EntityId>>,
    retry: HashSet<EntityId>,
    sender: mpsc::SyncSender<Key>,
}

// Cache hits update recency without emitting a GPUI global-change effect per row.
struct IconStore(RefCell<Cache>);

impl Global for IconStore {}

pub(super) fn lookup(
    source: Source,
    size: f32,
    window: &mut Window,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    let pixels = size * window.scale_factor();
    let key = Key {
        source,
        pixels: if pixels <= 16. {
            16
        } else if pixels <= 32. {
            32
        } else {
            48
        },
    };
    if cx.try_global::<IconStore>().is_none() {
        let cache = Cache::start(cx);
        cx.set_global(IconStore(RefCell::new(cache)));
    }
    let mut cache = cx.global::<IconStore>().0.borrow_mut();
    if let Some(entry) = cache.entries.get(&key)
        && Instant::now() < entry.expires
    {
        return entry.image.clone();
    }
    let view = window.current_view();
    if let Some(waiting) = cache.pending.get_mut(&key) {
        waiting.insert(view);
    } else if cache.pending.len() >= MAX_PENDING {
        cache.retry.insert(view);
    } else if cache.sender.try_send(key.clone()).is_ok() {
        cache.pending.insert(key, HashSet::from([view]));
    }
    None
}

impl Cache {
    fn start(cx: &mut App) -> Self {
        let (sender, requests) = mpsc::sync_channel::<Key>(MAX_PENDING);
        let (results, mut completed) = unbounded();
        let _ = std::thread::Builder::new()
            .name("kite-shell-icons".into())
            .spawn(move || {
                // No COM pointer or GDI handle crosses the thread boundary.
                if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_err() {
                    return;
                }
                let generic = shell::generic_indices();
                for key in requests {
                    let side = key.pixels as u32;
                    let remote = matches!(&key.source, Source::Item(path, _)
                        if crate::windows_capability_ui::device_is_network_path(path));
                    let image = if remote {
                        None
                    } else {
                        shell::load(&key.source, key.pixels, &generic)
                    }
                    .and_then(|data| image::RgbaImage::from_raw(side, side, data))
                    .map(|buffer| Arc::new(RenderImage::new([image::Frame::new(buffer)])));
                    if results.unbounded_send((key, image)).is_err() {
                        break;
                    }
                }
                unsafe { CoUninitialize() };
            });
        cx.spawn(async move |cx| {
            while let Ok(first) = completed.recv().await {
                // Coalesce a whole screen of results into one repaint per view.
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                cx.update(|cx| {
                    let cache = cx.global_mut::<IconStore>().0.get_mut();
                    let mut views = std::mem::take(&mut cache.retry);
                    let mut evicted = Vec::new();
                    for (key, image) in std::iter::once(first)
                        .chain(std::iter::from_fn(|| completed.try_recv().ok()))
                    {
                        if let Some(waiting) = cache.pending.remove(&key)
                            && image.is_some()
                        {
                            views.extend(waiting);
                        }
                        let ttl = if image.is_some() { 600 } else { 60 };
                        let entry = Cached {
                            image,
                            expires: Instant::now() + Duration::from_secs(ttl),
                        };
                        if let Some((_, old)) = cache.entries.push(key, entry)
                            && let Some(image) = old.image
                        {
                            evicted.push(image);
                        }
                    }
                    for image in evicted {
                        cx.drop_image(image, None);
                    }
                    for view in views {
                        cx.notify(view);
                    }
                });
            }
        })
        .detach();
        Self {
            entries: LruCache::new(NonZeroUsize::new(CACHE_SIZE).unwrap()),
            pending: HashMap::new(),
            retry: HashSet::new(),
            sender,
        }
    }
}
