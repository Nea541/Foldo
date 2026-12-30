from __future__ import annotations

import io
import os
import platform
import shutil
import struct
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

REPO_ROOT = Path(__file__).resolve().parents[2]
ASSETS = REPO_ROOT / "assets"
SVG_SOURCE = Path(__file__).with_name("kite-icon.svg")
MASTER_PATH = ASSETS / "kite-icon-master.png"
ICO_PATH = ASSETS / "kite.ico"
ICNS_PATH = ASSETS / "kite.icns"
PREVIEW_PATH = ASSETS / "kite-icon-preview.png"

CANVAS_SIZE = 1024
ICO_SIZES = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)
ICNS_TYPES = (
    ("icp4", 16),
    ("icp5", 32),
    ("icp6", 64),
    ("ic07", 128),
    ("ic08", 256),
    ("ic09", 512),
    ("ic10", 1024),
    ("ic11", 32),
    ("ic12", 64),
    ("ic13", 256),
    ("ic14", 512),
)


def browser_candidates():
    configured = os.environ.get("KITE_ICON_BROWSER")
    if configured:
        yield Path(configured)

    system = platform.system()
    if system == "Windows":
        for path in (
            Path(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
            Path(r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe"),
            Path(r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"),
            Path(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"),
        ):
            yield path
    elif system == "Darwin":
        for path in (
            Path("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"),
            Path("/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"),
            Path("/Applications/Chromium.app/Contents/MacOS/Chromium"),
        ):
            yield path

    for command in (
        "google-chrome",
        "google-chrome-stable",
        "chromium",
        "chromium-browser",
        "microsoft-edge",
        "chrome",
    ):
        resolved = shutil.which(command)
        if resolved:
            yield Path(resolved)


def find_browser() -> Path:
    for candidate in browser_candidates():
        if candidate.is_file():
            return candidate
    raise RuntimeError(
        "Chrome, Edge, or Chromium is required to render the SVG master. "
        "Set KITE_ICON_BROWSER to the browser executable."
    )


def render_master() -> Image.Image:
    if not SVG_SOURCE.is_file():
        raise RuntimeError(f"missing SVG icon source: {SVG_SOURCE}")

    browser = find_browser()
    with tempfile.TemporaryDirectory(prefix="kite-icon-") as temp_dir:
        temp = Path(temp_dir)
        screenshot = temp / "kite-icon.png"
        profile = temp / "browser-profile"
        command = [
            str(browser),
            "--headless=new",
            "--disable-gpu",
            "--disable-extensions",
            "--disable-background-networking",
            "--hide-scrollbars",
            "--no-first-run",
            "--force-device-scale-factor=1",
            "--default-background-color=00000000",
            f"--window-size={CANVAS_SIZE},{CANVAS_SIZE}",
            f"--user-data-dir={profile}",
            f"--screenshot={screenshot}",
            SVG_SOURCE.as_uri(),
        ]
        # Browser subprocesses can hold a pipe open after the renderer exits.
        with tempfile.TemporaryFile() as log:
            result = subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, timeout=60)
            if result.returncode != 0:
                log.seek(0)
                message = log.read().decode("utf-8", errors="replace").strip()
                raise RuntimeError(f"browser failed to render SVG: {message}")
        if not screenshot.is_file():
            raise RuntimeError("browser did not create the icon screenshot")

        image = Image.open(screenshot).convert("RGBA")
        if image.size != (CANVAS_SIZE, CANVAS_SIZE):
            raise RuntimeError(f"unexpected screenshot size: {image.size}")
        if image.getpixel((0, 0))[3] != 0:
            raise RuntimeError("rendered icon is not transparent at the canvas edge")
        return image


def icon_frame(master: Image.Image, size: int) -> Image.Image:
    # Lanczos leaves a faint ring of alpha at the four corners of the 16px icon.
    resampling = Image.Resampling.BICUBIC if size == 16 else Image.Resampling.LANCZOS
    frame = master.resize((size, size), resampling)
    corners = (0, size - 1)
    if any(frame.getpixel((x, y))[3] for x in corners for y in corners):
        raise RuntimeError(f"nontransparent icon corner at {size}px")
    return frame


def macos_canvas(master: Image.Image) -> Image.Image:
    # The 928-unit folder occupies 824 pixels of a 1024-pixel Dock canvas.
    side = 910
    inset = (CANVAS_SIZE - side) // 2
    canvas = Image.new("RGBA", master.size)
    canvas.alpha_composite(master.resize((side, side), Image.Resampling.LANCZOS), (inset, inset))
    return canvas


def write_icns(master: Image.Image) -> None:
    chunks = []
    for kind, size in ICNS_TYPES:
        payload_buffer = io.BytesIO()
        icon_frame(master, size).save(
            payload_buffer,
            format="PNG",
            optimize=True,
        )
        payload = payload_buffer.getvalue()
        chunks.append(kind.encode("ascii") + struct.pack(">I", len(payload) + 8) + payload)
    body = b"".join(chunks)
    ICNS_PATH.write_bytes(b"icns" + struct.pack(">I", len(body) + 8) + body)


def font_candidates(bold: bool):
    if platform.system() == "Windows":
        fonts = Path(r"C:\Windows\Fonts")
        return (
            fonts / ("segoeuib.ttf" if bold else "segoeui.ttf"),
            fonts / ("arialbd.ttf" if bold else "arial.ttf"),
        )
    if platform.system() == "Darwin":
        return (
            Path("/System/Library/Fonts/SFNS.ttf"),
            Path("/System/Library/Fonts/Helvetica.ttc"),
        )
    return (
        Path("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf" if bold else "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        Path("/usr/share/fonts/truetype/liberation2/LiberationSans-Bold.ttf" if bold else "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf"),
    )


def load_font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for candidate in font_candidates(bold):
        if candidate.is_file():
            try:
                return ImageFont.truetype(str(candidate), size=size)
            except OSError:
                pass
    return ImageFont.load_default()


def build_preview(master: Image.Image, macos: Image.Image) -> Image.Image:
    board = Image.new("RGBA", (1200, 740))
    draw = ImageDraw.Draw(board)
    heading, caption, label = load_font(38, True), load_font(18), load_font(14)
    for x, icon, title, background, text, muted, line in (
        (0, master, "Windows", "#f2f5fa", "#14223e", "#50637f", "#dce3ec"),
        (600, macos, "macOS", "#11192b", "#f4f8ff", "#b0bed9", "#2e3950"),
    ):
        draw.rectangle((x, 0, x + 599, 739), fill=background)
        draw.text((x + 44, 40), "Foldo", fill=text, font=heading, anchor="lt")
        draw.text((x + 556, 54), title, fill=muted, font=caption, anchor="rt")
        board.alpha_composite(icon.resize((408, 408), Image.Resampling.LANCZOS), (x + 96, 102))
        draw.line((x + 44, 534, x + 556, 534), fill=line)
        for size, center in zip((128, 64, 48, 32, 24, 16), (110, 228, 320, 400, 470, 534)):
            sample = icon_frame(icon, size)
            board.alpha_composite(sample, (x + center - size // 2, 616 - size // 2))
            draw.text((x + center, 694), f"{size} px", fill=muted, font=label, anchor="mt")
    return board.convert("RGB")


def main() -> None:
    master = render_master()
    MASTER_PATH.parent.mkdir(parents=True, exist_ok=True)
    master.save(MASTER_PATH, format="PNG", optimize=True)
    frames = [icon_frame(master, size) for size in ICO_SIZES]
    master.save(ICO_PATH, format="ICO", sizes=[frame.size for frame in frames], append_images=frames)
    macos = macos_canvas(master)
    write_icns(macos)
    build_preview(master, macos).save(PREVIEW_PATH, format="PNG", optimize=True)

    print(f"source  {SVG_SOURCE}")
    print(f"master  {MASTER_PATH}")
    print(f"windows {ICO_PATH}")
    print(f"macos   {ICNS_PATH}")
    print(f"preview {PREVIEW_PATH}")


if __name__ == "__main__":
    main()
