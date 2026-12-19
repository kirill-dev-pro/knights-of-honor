import functools, http.server, sys
class S(http.server.ThreadingHTTPServer):
    request_queue_size = 256
h = functools.partial(http.server.SimpleHTTPRequestHandler, directory=sys.argv[2])
S(("127.0.0.1", int(sys.argv[1])), h).serve_forever()
