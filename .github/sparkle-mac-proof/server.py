import errno, functools, http.server, io, select, ssl, sys, time


def say(line):
    print("server: " + line, file=sys.stderr, flush=True)


class Channel(io.RawIOBase):
    def __init__(self, sock, context):
        self.sock = sock
        self.incoming, self.outgoing = ssl.MemoryBIO(), ssl.MemoryBIO()
        self.tls = context.wrap_bio(self.incoming, self.outgoing, server_side=True)
        self.full = 0
        self.until(self.tls.do_handshake)

    def readable(self):
        return True

    def writable(self):
        return True

    def send_out(self):
        view = memoryview(self.outgoing.read())
        while view:
            try:
                view = view[self.sock.send(view):]
            except OSError as e:
                if e.errno not in (errno.ENOBUFS, errno.EAGAIN, errno.EWOULDBLOCK):
                    raise
                self.full += 1
                select.select([], [self.sock], [], 1)
                if e.errno == errno.ENOBUFS:
                    time.sleep(0.005)

    def until(self, step, *args):
        while True:
            try:
                result = step(*args)
            except ssl.SSLWantReadError:
                self.send_out()
                data = self.sock.recv(65536)
                if not data:
                    raise ConnectionResetError("the client closed the connection")
                self.incoming.write(data)
                continue
            self.send_out()
            return result

    def readinto(self, buffer):
        try:
            data = self.until(self.tls.read, len(buffer))
        except (ssl.SSLZeroReturnError, ConnectionResetError):
            return 0
        buffer[: len(data)] = data
        return len(data)

    def write(self, data):
        self.until(self.tls.write, data)
        return len(data)


def handler(context):
    class Handler(http.server.SimpleHTTPRequestHandler):
        def setup(self):
            self.connection = self.request
            self.channel = Channel(self.request, context)
            self.rfile = io.BufferedReader(self.channel, 65536)
            self.wfile = self.channel

        def copyfile(self, source, outputfile):
            sent = 0
            try:
                while True:
                    chunk = source.read(1 << 16)
                    if not chunk:
                        break
                    outputfile.write(chunk)
                    sent += len(chunk)
            except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError) as e:
                say("the client stopped taking %s after %d bytes: %r" % (self.path, sent, e))
                raise
            except Exception as e:
                say("sending %s failed after %d bytes: %r" % (self.path, sent, e))
                raise
            say("sent %s: %d bytes, %d sends again after a full buffer" % (self.path, sent, self.channel.full))

        def finish(self):
            try:
                self.channel.tls.unwrap()
            except ssl.SSLError:
                pass
            try:
                self.channel.send_out()
            except OSError:
                pass

    return Handler


def main():
    root, cert, key = sys.argv[1:4]
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(cert, key)
    Handler = handler(context)
    server = http.server.ThreadingHTTPServer(
        ("127.0.0.1", 443), functools.partial(Handler, directory=root)
    )
    server.serve_forever()


if __name__ == "__main__":
    main()
