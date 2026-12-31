"""Thay hình trong libs/ui/src/icons.rs bằng Font Awesome Free.

    npm pack @fortawesome/fontawesome-free@7.3.1
    python tools/fontawesome.py <thư mục svgs đã giải nén>

Tên icon trong mã giữ nguyên, chỉ đổi hình. Logo mà Font Awesome không có thì để như cũ.
Chạy lại nhiều lần vẫn ra cùng một kết quả.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RUST = ROOT / "libs/ui/src/icons.rs"
PIXELS = ROOT / "libs/ui/assets/icon-color.bin"
# Khung 512 của Font Awesome nằm trong ô vuông này, để cỡ nhìn ngang với chữ bên cạnh.
BOX = 640
SIZES = [16, 17, 19, 20, 22, 25, 28, 32, 40, 48, 64, 96]

F = {
    "add": "plus", "airplane": "plane", "airplane-take-off": "plane-departure", "alert": "bell",
    "alert-off": "bell-slash", "apps": "shapes", "apps-list": "list", "archive": "file-zipper", "arrow-clockwise": "rotate-right",
    "arrow-down": "arrow-down", "arrow-download": "download", "arrow-enter-left": "arrow-turn-down@flip",
    "arrow-expand": "expand", "arrow-maximize": "up-right-and-down-left-from-center",
    "arrow-swap": "right-left", "arrow-up": "arrow-up", "arrow-upload": "upload", "attach": "paperclip",
    "battery-8": "battery-three-quarters", "battery-saver": "leaf", "beaker": "flask",
    "bluetooth": "brands/bluetooth-b", "bluetooth-connected": "brands/bluetooth", "bot": "robot",
    "bot-sparkle": "wand-magic-sparkles", "braces": "code", "branch": "code-branch", "branch-fork": "code-fork",
    "branch-request": "code-pull-request", "brightness-high": "sun", "broom": "broom", "bug": "bug",
    "calculator": "calculator", "calculator-multiple": "square-root-variable", "calendar-ltr": "calendar-days",
    "cellular-data-1": "signal", "chat": "comment", "checkmark": "check", "checkmark-circle": "circle-check",
    "chevron-down": "chevron-down", "chevron-left": "chevron-left", "chevron-right": "chevron-right",
    "chevron-up": "chevron-up", "clipboard": "clipboard", "clipboard-code": "file-code", "clock": "clock",
    "code": "code", "color": "palette", "copy": "copy", "cube": "cube", "cube-multiple": "cubes",
    "cursor-click": "arrow-pointer", "cut": "scissors", "dark-theme": "circle-half-stroke", "data-usage": "chart-simple",
    "database": "database", "delete": "trash-can", "desktop": "desktop", "desktop-arrow-right": "display",
    "desktop-pulse": "heart-pulse", "developer-board": "microchip", "dismiss": "xmark", "document": "file-lines",
    "document-multiple": "copy", "drink-coffee": "mug-hot", "edit": "pen", "emoji-sparkle": "face-smile",
    "error-circle": "circle-exclamation", "eye": "eye", "eye-off": "eye-slash", "eyedropper": "eye-dropper",
    "fast-forward": "forward", "flash": "bolt", "folder": "folder", "folder-open": "folder-open",
    "gamepad": "gamepad", "gauge": "gauge-high", "globe": "globe", "gpu": "tv", "grid": "table-cells-large",
    "hard-drive": "hard-drive", "headphones": "headphones", "history": "clock-rotate-left", "home": "house",
    "hourglass": "hourglass-half", "image": "image", "info": "circle-info", "key": "key",
    "keyboard": "keyboard", "laptop": "laptop", "layer": "layer-group", "layer-diagonal": "clone",
    "layout-column-two-split-right": "table-columns", "layout-row-two": "grip-lines", "leaf-one": "seedling",
    "leaf-two": "leaf", "lock-closed": "lock", "lock-open": "lock-open", "mic": "microphone",
    "mic-off": "microphone-slash", "money": "money-bill", "more-horizontal": "ellipsis", "mouse": "computer-mouse",
    "music": "music", "news": "newspaper", "next": "forward-step", "number-symbol": "hashtag",
    "open": "arrow-up-right-from-square", "options": "sliders", "paint-bucket": "fill-drip", "pause": "pause",
    "person": "user", "phone": "mobile-screen", "pin": "thumbtack", "pin-off": "thumbtack-slash", "play": "play",
    "plug-connected": "plug", "plug-disconnected": "plug-circle-xmark", "power": "power-off",
    "previous": "backward-step", "projection-screen": "person-chalkboard", "pulse": "wave-square",
    "puzzle-piece": "puzzle-piece", "ram": "memory", "re-order-dots-vertical": "grip-vertical",
    "rewind": "backward", "rocket": "rocket", "router": "network-wired", "ruler": "ruler",
    "scale-fill": "weight-scale", "scales": "scale-balanced", "screenshot": "crop-simple",
    "search": "magnifying-glass", "server": "server", "settings": "gear", "shield-checkmark": "shield-halved",
    "sleep": "moon", "sparkle": "wand-magic-sparkles", "speaker-1": "volume-low", "speaker-2": "volume-high",
    "speaker-mute": "volume-xmark", "stack": "layer-group", "star": "star", "sticker": "note-sticky",
    "subtract": "minus", "task-list-square-ltr": "list-check", "temperature": "temperature-half",
    "text-bullet-list": "list-ul", "text-font": "font", "text-t": "t", "timer": "stopwatch",
    "toggle-left": "toggle-off", "top-speed": "gauge-high", "usb-stick": "brands/usb", "video": "film",
    "warning": "triangle-exclamation", "weather-cloudy": "cloud", "weather-moon": "moon",
    "weather-partly-cloudy-day": "cloud-sun", "weather-rain": "cloud-rain", "weather-sunny": "sun",
    "wifi-1": "wifi", "wifi-2": "wifi", "wifi-3": "wifi#2", "wifi-4": "wifi#1", "wifi-off": "wifi@slash",
    "window": "window-maximize", "window-console": "terminal", "window-multiple": "window-restore",
    "wrench-screwdriver": "screwdriver-wrench",
}

K = {
    "apps": "table-cells-large", "apps-list": "list", "bot-sparkle": "wand-magic-sparkles",
    "branch": "code-branch", "calendar": "calendar-days", "calendar-clock": "calendar-check", "camera": "camera",
    "clipboard": "clipboard", "clock": "clock", "clock-alarm": "clock", "cloud": "cloud",
    "code-bracket": "code", "coin-multiple": "coins", "cpu": "microchip", "data-line": "chart-line",
    "data-pie": "chart-pie", "data-trending": "arrow-trend-up", "database": "database",
    "document-text": "file-lines", "globe": "globe", "gpu": "tv", "headphones": "headphones", "heart": "heart",
    "history": "clock-rotate-left", "image": "image", "lightbulb": "lightbulb", "lock-shield": "user-shield",
    "mail": "envelope", "news": "newspaper", "paint-brush": "paintbrush", "person-key": "key", "plug": "plug",
    "puzzle-piece": "puzzle-piece", "ram": "memory", "receipt": "receipt", "settings": "gear",
    "shield-checkmark": "shield-halved", "table": "table", "weather-sunny-low": "sun",
    "wrench-screwdriver": "screwdriver-wrench",
    "w-clear-day": "sun", "w-clear-night": "moon", "w-cloudy": "cloud", "w-drizzle": "cloud-rain",
    "w-fog": "smog", "w-overcast": "cloud", "w-partly-cloudy-day": "cloud-sun",
    "w-partly-cloudy-night": "cloud-moon", "w-rain": "cloud-showers-heavy", "w-sleet": "cloud-meatball",
    "w-snow": "snowflake", "w-sunrise": "sun", "w-sunset": "sun", "w-thunderstorms": "cloud-bolt",
    "w-wind": "wind", "w-moon-new": "regular/circle", "w-moon-full": "circle",
    "w-moon-first-quarter": "circle-half-stroke@flip", "w-moon-last-quarter": "circle-half-stroke",
    "w-moon-waxing-gibbous": "circle-half-stroke@flip", "w-moon-waning-gibbous": "circle-half-stroke",
    "w-moon-waxing-crescent": "moon@flip", "w-moon-waning-crescent": "moon",
}

# Logo: tên trong mã -> tên trong bộ brands. Chỉ dùng khi bộ Font Awesome đang đọc có hình đó.
BRANDS = {
    "windows11": "windows", "node": "node-js", "x": "x-twitter", "sub-applemusic": "apple",
    "sub-appletv": "apple", "sub-icloud": "apple", "claudecode": "claude", "codex": "openai",
    "sub-googlegemini": "google", "gemini": "google", "google-analytics": "google",
    "search-console": "google", "powershell": "solid/terminal", "sub-digitalocean": "digital-ocean",
}

NUMBER = re.compile(r"[-+]?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?", re.I)
ARGS = {"m": 2, "l": 2, "h": 1, "v": 1, "c": 6, "s": 4, "q": 4, "t": 2, "a": 7, "z": 0}


def commands(d):
    """Tách đường nét thành từng lệnh toạ độ tuyệt đối."""
    at, cmd, x, y, sx, sy = 0, None, 0.0, 0.0, 0.0, 0.0
    while True:
        while at < len(d) and d[at] in " ,\n\t":
            at += 1
        if at >= len(d):
            return
        if d[at].isalpha():
            cmd = d[at]
            at += 1
        elif cmd in "mM":
            cmd = "l" if cmd == "m" else "L"
        low, args = cmd.lower(), []
        for i in range(ARGS[low]):
            while d[at] in " ,\n\t":
                at += 1
            if low == "a" and i in (3, 4):
                args.append(float(d[at]))
                at += 1
                continue
            m = NUMBER.match(d, at)
            args.append(float(m[0]))
            at = m.end()
        rel = cmd.islower()
        if low == "z":
            x, y = sx, sy
        elif low == "h":
            x = args[0] + (x if rel else 0)
            low, args = "l", [x, y]
        elif low == "v":
            y = args[0] + (y if rel else 0)
            low, args = "l", [x, y]
        elif low == "a":
            args[5] += x if rel else 0
            args[6] += y if rel else 0
            x, y = args[5:]
        else:
            args = [v + ((y if i % 2 else x) if rel else 0) for i, v in enumerate(args)]
            x, y = args[-2:]
        if low == "m":
            sx, sy = x, y
        yield low.upper(), args


def number(v):
    s = f"{v:.1f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def shape(svgs, name):
    """Đường nét của một hình, đã đặt giữa ô vuông `BOX`."""
    name, _, twist = name.partition("@")
    name, _, arcs = name.partition("#")
    folder, _, file = name.rpartition("/")
    path = svgs / (folder or "solid") / f"{file}.svg"
    if not path.exists():
        return None
    svg = path.read_text("utf-8")
    w, h = map(float, re.search(r'viewBox="0 0 ([\d.]+) ([\d.]+)"', svg).groups())
    parts = [list(commands(d)) for d in re.findall(r'<path[^>]*\bd="([^"]+)"', svg)]
    cmds = [c for p in parts for c in p]
    if arcs:
        # Sóng yếu là cùng hình đó bớt vòng ngoài: giữ các nét thấp nhất.
        subs = []
        for c in cmds:
            if c[0] == "M":
                subs.append([])
            subs[-1].append(c)
        top = lambda sub: min(a[-1] for _, a in sub if a)
        subs.sort(key=top, reverse=True)
        cmds = [c for sub in subs[: int(arcs)] for c in sub]
    side = max(BOX, w, h)
    dx, dy = (side - w) / 2, (side - h) / 2
    out = []
    for op, a in cmds:
        a = list(a)
        if twist == "flip":
            if op == "A":
                a[2], a[4], a[5] = -a[2], 1 - a[4], w - a[5]
            else:
                a = [v if i % 2 else w - v for i, v in enumerate(a)]
        if op == "A":
            a[5] += dx
            a[6] += dy
        else:
            a = [v + (dy if i % 2 else dx) for i, v in enumerate(a)]
        out.append(op + " ".join(map(number, a)))
    if twist == "slash":
        # Font Awesome Free không có wifi gạch chéo, nên mượn nét gạch thẳng cùng độ dày.
        out.append("M86 52L52 86L554 588L588 554Z")
    return side, "".join(out)


def choose(name):
    kind, _, rest = name.partition("-")
    if kind == "f":
        return F.get(rest)
    if kind == "k":
        return K[rest]
    if kind in "im":
        brand = BRANDS.get(rest, rest.removeprefix("sub-"))
        return brand if "/" in brand else f"brands/{brand}"
    return None


def main():
    svgs = Path(sys.argv[1])
    text = RUST.read_bytes().decode("utf-8")
    eol = "\r\n" if "\r\n" in text else "\n"
    text = text.replace("\r\n", "\n")
    mono_at = re.search(r"pub static MONO: [^\n]*= &\[\n(.*?)\n\];", text, re.S)
    mono = {
        m[1]: (float(m[2]), m[3], m[4] == "true")
        for m in re.finditer(r'^    \("([^"]+)", ([\d.]+), "([^"]*)", (true|false)\),$', mono_at[1], re.M)
    }
    color_at = re.search(r"pub static COLOR: Sheet = &\[\n(.*?)\n\];", text, re.S)
    color = [
        (m[1], [int(v) for v in m[2].split(",")])
        for m in re.finditer(r'^    \("([^"]+)", \[([^\]]+)\]\),$', color_at[1], re.M)
    ]
    kept, missing = [], []
    names = sorted(set(mono) | {n for n, _ in color})
    for name in names:
        want = choose(name)
        found = shape(svgs, want) if want else None
        if found:
            mono[name] = (found[0], found[1], False)
        elif name[0] in "fk":
            missing.append(f"{name} -> {want}")
        else:
            kept.append(name)
    if missing:
        sys.exit("Font Awesome thiếu: " + ", ".join(missing))

    # Ảnh màu của những icon đã thành nét thì bỏ khỏi tệp.
    left = [(n, at) for n, at in color if n not in mono]
    pixels = PIXELS.read_bytes()
    packed, offsets = bytearray(), {n: [] for n, _ in left}
    for i, size in enumerate(SIZES):
        for name, at in left:
            offsets[name].append(len(packed))
            packed += pixels[at[i] : at[i] + size * size * 4]
    rows = [
        f'    ("{n}", {float(side)}, "{d}", {"true" if odd else "false"}),' for n, (side, d, odd) in sorted(mono.items())
    ]
    text = text.replace(mono_at[1], "\n".join(rows))
    text = text.replace(color_at[1], "\n".join(f'    ("{n}", {offsets[n]}),' for n, _ in left))
    RUST.write_bytes(text.replace("\n", eol).encode("utf-8"))
    PIXELS.write_bytes(packed)
    print(f"{len(names) - len(kept)} icon từ Font Awesome, giữ nguyên {len(kept)}: {' '.join(kept)}")


main()
