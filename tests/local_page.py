"""Serve only these two static test pages on loopback. No files or request logs."""
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
import subprocess,sys
class Page(BaseHTTPRequestHandler):
    def log_message(self,*args):pass
    def do_GET(self):
        if self.path not in ('/','/private'):return self.send_error(404)
        private=self.path=='/private'
        content="""<!doctype html><html lang=en><meta charset=utf-8>
        <title>Hasaki · Test offline</title><style>
        body{font:18px/1.65 system-ui;max-width:690px;margin:12vh auto;padding:32px;color:#193739}
        article{font:26px/1.65 Georgia;border-left:3px solid #047864;padding:0 24px}
        a{color:#007565}input{display:block;font:16px system-ui;padding:10px}</style><body>
        <h1>Hasaki · Kiểm tra tra nhanh</h1>"""
        content+=('<p>Không được hiện thẻ trên trang này. Ô bên dưới chỉ là mẫu trống.</p><input type=password disabled placeholder="Không nhập dữ liệu"><a href="/">Trang thường</a>' if private else
        '<p>Bôi đen <b>browser</b>, <b>ran</b>, hoặc <b>Thank you</b>. Nhấn Esc để đóng thẻ.</p><a href="/private">Kiểm tra trang có ô mật khẩu</a>')
        content+="""<article>A lightweight browser runs on my laptop. Yesterday I ran a test.
        Thank you for reading.</article><p contenteditable>Đoạn soạn thảo. Bôi đen tại đây sẽ không hiện thẻ.</p></body></html>"""
        data=content.encode('utf8')
        self.send_response(200)
        self.send_header('Content-Type','text/html; charset=utf-8')
        self.send_header('Content-Length',str(len(data)))
        self.send_header('Cache-Control','no-store')
        self.end_headers();self.wfile.write(data)
if __name__=='__main__':
    with HTTPServer(('127.0.0.1',0),Page) as server:
        url='http://127.0.0.1:'+str(server.server_port)+'/'
        print(url,flush=True)
        if len(sys.argv)>1:subprocess.Popen([str(Path(sys.argv[1]).resolve()),url])
        try:server.serve_forever()
        except KeyboardInterrupt:pass
