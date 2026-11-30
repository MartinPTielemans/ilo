import http.server
import json
import socketserver
import sys


class Handler(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        try:
            count = json.loads(body)
        except ValueError:
            count = body.decode("utf-8", "replace")
        line = {
            "method": "POST",
            "path": self.path,
            "type": self.headers.get("Content-Type"),
            "cookie": "Cookie" in self.headers,
            "headers": sorted(self.headers.keys()),
            "count": count,
        }
        print(json.dumps(line, sort_keys=True), flush=True)
        self.send_response(503 if self.path.startswith("/refuse") else 204)
        self.end_headers()

    def do_GET(self):
        print(json.dumps({"method": "GET", "path": self.path}), flush=True)
        self.send_response(404)
        self.end_headers()

    def log_message(self, *args):
        pass


server = socketserver.TCPServer(("127.0.0.1", 0), Handler)
with open(sys.argv[1], "w") as f:
    f.write(str(server.server_address[1]))
server.serve_forever()
