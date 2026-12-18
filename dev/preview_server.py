#!/usr/bin/env python3
"""Tiny dev preview server for TELA Studio frontend visual QA (not part of the Tauri app).
Usage: python dev/preview_server.py [--port 8791] [--studio <项目根目录>]
Open:  http://127.0.0.1:8791/?mock=1
"""
import argparse, json, mimetypes, os, re
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlparse

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "src"

MIME = {
    ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8",
    ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".webp": "image/webp", ".svg": "image/svg+xml",
    ".mp4": "video/mp4", ".mov": "video/quicktime", ".webm": "video/webm", ".wav": "audio/wav", ".mp3": "audio/mpeg",
    ".json": "application/json; charset=utf-8", ".txt": "text/plain; charset=utf-8",
}

def scan_examples(studio: Path):
    out = []
    ex_root = studio / "examples"
    if not ex_root.is_dir():
        return out
    for d in sorted([p for p in ex_root.iterdir() if p.is_dir() and (p / "example.json").is_file()], key=lambda p: p.name):
        try:
            raw = json.loads((d / "example.json").read_text(encoding="utf-8"))
        except Exception:
            continue
        pf = raw.get("prompt_file") or "prompt.txt"
        prompt = (d / pf).read_text(encoding="utf-8").strip() if (d / pf).is_file() else ""
        files = raw.get("files") or {}
        first = files.get("first_frame")
        last = files.get("last_frame")
        refs = []
        avail = True
        if first:
            if (d / first).is_file():
                first = str((d / first).resolve())
            else:
                avail = False; first = None
        if last:
            if (d / last).is_file():
                last = str((d / last).resolve())
            else:
                avail = False; last = None
        for r in files.get("refs") or []:
            p = d / r["file"]
            if p.is_file():
                refs.append({"path": str(p.resolve()), "kind": r.get("kind") or "image"})
            else:
                avail = False
        previews = sorted([p for p in d.iterdir() if p.name.startswith("preview__") and p.suffix.lower() in (".jpg", ".jpeg", ".png", ".webp")])
        outputs = sorted([p for p in d.iterdir() if p.name.startswith("output__") and p.suffix.lower() == ".mp4"])
        if raw.get("mode") == "i2v" and not first:
            avail = False
        if raw.get("mode") == "ref" and not refs:
            avail = False
        frames = int(raw.get("frames") or 73)
        gm = raw.get("guide_megapixels")
        gm = "" if gm is None else str(gm)
        out.append({
            "id": raw.get("id"), "dir": d.name, "mode": raw.get("mode") or "i2v", "title": raw.get("title") or raw.get("id"),
            "size": raw.get("size") or "736x1024", "frames": frames, "seed": raw.get("seed") if raw.get("seed") is not None else -1,
            "audio": raw.get("audio") or "generate", "guideMegapixels": gm, "note": raw.get("note") or "", "prompt": prompt,
            "firstFrame": str(Path(first)) if first else None, "lastFrame": str(Path(last)) if last else None,
            "refs": refs, "preview": str(previews[0].resolve()) if previews else None,
            "output": str(outputs[0].resolve()) if outputs else None, "available": avail,
            "durationLabel": f"{frames / 24.0:.2f}s",
        })
    return out

def make_handler(studio: Path):
    class Handler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def log_message(self, fmt, *args):
            pass

        def send_bytes(self, code, body, ctype, extra=None, head_only=False):
            self.send_response(code)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.send_header("Access-Control-Allow-Origin", "*")
            if extra:
                for k, v in extra.items():
                    self.send_header(k, v)
            self.end_headers()
            if not head_only:
                self.wfile.write(body)

        def send_file(self, path: Path, head_only=False):
            if not path.is_file():
                self.send_bytes(404, b"not found", "text/plain", head_only=head_only)
                return
            ctype = MIME.get(path.suffix.lower()) or mimetypes.guess_type(str(path))[0] or "application/octet-stream"
            size = path.stat().st_size
            rng = self.headers.get("Range")
            start, end = 0, size - 1
            code = 200
            extra = {"Accept-Ranges": "bytes"}
            if rng:
                m = re.match(r"bytes=(\d*)-(\d*)", rng)
                if m:
                    if m.group(1):
                        start = int(m.group(1))
                    if m.group(2):
                        end = int(m.group(2))
                    if not m.group(1) and m.group(2):
                        start = max(0, size - int(m.group(2)))
                        end = size - 1
                    end = min(end, size - 1)
                    if start > end or start >= size:
                        self.send_response(416)
                        self.send_header("Content-Range", f"bytes */{size}")
                        self.send_header("Content-Length", "0")
                        self.end_headers()
                        return
                    code = 206
                    extra["Content-Range"] = f"bytes {start}-{end}/{size}"
            length = end - start + 1
            self.send_response(code)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(length))
            self.send_header("Accept-Ranges", "bytes")
            self.send_header("Cache-Control", "no-store")
            if "Content-Range" in extra:
                self.send_header("Content-Range", extra["Content-Range"])
            self.end_headers()
            if head_only:
                return
            try:
                with open(path, "rb") as f:
                    f.seek(start)
                    remaining = length
                    while remaining > 0:
                        chunk = f.read(min(1 << 20, remaining))
                        if not chunk:
                            break
                        self.wfile.write(chunk)
                        remaining -= len(chunk)
            except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError):
                pass

        def do_OPTIONS(self):
            self.send_bytes(204, b"", "text/plain", {"Access-Control-Allow-Origin": "*", "Access-Control-Allow-Headers": "*"})

        def do_HEAD(self):
            self.do_GET(head_only=True)

        def do_GET(self, head_only=False):
            parsed = urlparse(self.path)
            path = unquote(parsed.path)
            if path == "/__api/examples":
                data = json.dumps({"examples": scan_examples(studio)}, ensure_ascii=False).encode("utf-8")
                self.send_bytes(200, data, "application/json; charset=utf-8", head_only=head_only)
                return
            if path.startswith("/__studio/"):
                rel = path[len("/__studio/"):]
                target = (studio / rel).resolve()
                try:
                    target.relative_to(studio.resolve())
                except ValueError:
                    self.send_bytes(403, b"forbidden", "text/plain", head_only=head_only)
                    return
                self.send_file(target, head_only)
                return
            rel = "index.html" if path in ("/", "") else path.lstrip("/")
            target = (SRC / rel).resolve()
            try:
                target.relative_to(SRC.resolve())
            except ValueError:
                self.send_bytes(403, b"forbidden", "text/plain", head_only=head_only)
                return
            self.send_file(target, head_only)

    return Handler

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=8791)
    ap.add_argument("--studio", default=os.environ.get("TELA_STUDIO_ROOT", str(ROOT)))
    a = ap.parse_args()
    studio = Path(a.studio)
    srv = ThreadingHTTPServer(("127.0.0.1", a.port), make_handler(studio))
    srv.daemon_threads = True
    print(f"TELA Studio preview: http://127.0.0.1:{a.port}/?mock=1  (studio={studio})", flush=True)
    srv.serve_forever()

if __name__ == "__main__":
    main()
