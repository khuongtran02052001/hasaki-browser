"""Hasaki Dev. Local stdio only. Start with the same port as the Dev window."""
import ctypes
import http.client
import json
import os
import time
from collections import deque
from functools import wraps
from pathlib import Path
from threading import RLock
from urllib.parse import urlsplit

from mcp.server.fastmcp import FastMCP
from mcp.types import ImageContent
from websockets.sync.client import connect
from websockets.exceptions import ConnectionClosed

server = FastMCP("Hasaki Dev")
port = int(os.environ.get("HASAKI_PORT", "9222"))
if not 1024 <= port <= 65535:
    raise ValueError("Invalid port")
user = ctypes.windll.user32
user.FindWindowW.restype = ctypes.c_void_p
user.FindWindowW.argtypes = [ctypes.c_wchar_p, ctypes.c_wchar_p]
user.PostMessageW.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_size_t, ctypes.c_ssize_t]
lock = RLock()
current = None
session = None


def window():
    hwnd = user.FindWindowW(None, f"Hasaki Browser Dev CDP {port}")
    if not hwnd:
        raise RuntimeError("Start Hasaki with --profile Dev --ai-debug-port=" + str(port))
    return hwnd


def local(url):
    u = urlsplit(url)
    return (u.scheme in ("http", "https") and u.hostname in ("127.0.0.1", "localhost", "::1")
            and u.username is None and "\\" not in url and not any(ord(c)<32 for c in url))


def targets():
    window()
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=3)
    try:
        conn.request("GET", "/json/list")
        response = conn.getresponse()
        if response.status != 200:
            raise RuntimeError("CDP unavailable")
        pages = json.loads(response.read(1048576))
        return {p["id"]: p for p in pages if p.get("type") == "page" and local(p.get("url", ""))}
    finally:
        conn.close()


class Page:
    def __init__(self, item):
        self.id = item["id"]
        u = urlsplit(item["webSocketDebuggerUrl"])
        if u.scheme != "ws" or u.port != port or u.hostname not in ("localhost","127.0.0.1") or not u.path.startswith("/devtools/page/"):
            raise ValueError("Invalid loopback CDP endpoint")
        self.ws = connect(f"ws://127.0.0.1:{port}{u.path}", proxy=None, max_size=48*1024*1024, open_timeout=4, close_timeout=1)
        self.seq = 0
        self.events = deque(maxlen=200)
        try:
            self.native_id()
            self.call("Runtime.enable")
            self.call("Network.enable", maxTotalBufferSize=0, maxResourceBufferSize=0)
        except Exception:
            self.ws.close()
            raise

    def native_id(self):
        value = self.js("window.__hasakiDevId")
        if type(value) is not int or value < 1:
            raise RuntimeError("Not an authorized Hasaki Dev tab")
        return value

    def call(self, method, **params):
        self.seq += 1
        self.ws.send(json.dumps(dict(id=self.seq, method=method, params=params)))
        deadline = time.monotonic()+15
        while True:
            msg = json.loads(self.ws.recv(timeout=max(0,deadline-time.monotonic())))
            if msg.get("id") == self.seq:
                if "error" in msg:
                    raise RuntimeError(msg["error"]["message"])
                return msg["result"]
            event, p = msg.get("method"), msg.get("params", {})
            if event == "Runtime.executionContextsCleared":
                self.events.clear()
            elif event == "Runtime.consoleAPICalled":
                content = " ".join(str(a.get("value",a.get("description","")))[:500] for a in p["args"])
                self.events.append(("console",p["type"],content[:2000]))
            elif event == "Runtime.exceptionThrown":
                d = p["exceptionDetails"]
                self.events.append(("error","error",d.get("exception",{}).get("description",d.get("text"))[:2000]))
            elif event == "Network.loadingFailed":
                self.events.append(("request",p["type"],p["errorText"]))
            elif event == "Network.responseReceived":
                r=p["response"]
                if r["status"] >= 400 and local(r["url"]):
                    self.events.append(("request",str(r["status"]),urlsplit(r["url"]).path[:512]))

    def js(self, expr):
        r = self.call("Runtime.evaluate", expression=expr, returnByValue=True, awaitPromise=True)
        if "exceptionDetails" in r:
            raise ValueError(r["exceptionDetails"]["text"])
        return r["result"].get("value")


def page(target=None):
    global current, session
    items = targets()
    key = target or current or next(iter(items),None)
    if key not in items:
        raise ValueError("Switch to a live loopback tab")
    if session is None or session.id != key:
        if session:
            session.ws.close()
            session=None
        session=Page(items[key])
    current=key
    session.native_id()
    return session


def tool(fn):
    @wraps(fn)
    def guarded(*args,**kwargs):
        global session
        with lock:
            try:
                return fn(*args,**kwargs)
            except (OSError,TimeoutError,RuntimeError,ConnectionClosed):
                if session:
                    session.ws.close()
                    session=None
                raise
    return server.tool()(guarded)


@tool
def list_tabs():
    return [dict(id=i,title=p["title"],url=p["url"].split("?")[0].split("#")[0]) for i,p in targets().items()]


@tool
def switch_tab(id: str):
    native=page(id).native_id()
    if not user.PostMessageW(window(),0x85d1,native,0):
        raise OSError("Cannot select tab")
    return id


@tool
def open_tab(url: str):
    if not local(url):
        raise ValueError("Loopback only")
    before=targets()
    if not user.PostMessageW(window(),0x85d1,0,0):
        raise OSError("Cannot open tab")
    for _ in range(60):
        time.sleep(.1)
        for key in targets().keys()-before.keys():
            try:
                p=page(key)
            except (RuntimeError,ValueError):
                continue
            p.call("Page.navigate",url=url)
            return key
    raise TimeoutError("No new Dev tab")


@tool
def navigate(url: str):
    if not local(url):
        raise ValueError("Loopback only")
    return page().call("Page.navigate",url=url)


@tool
def reload(ignoreCache: bool=True):
    return page().call("Page.reload",ignoreCache=ignoreCache)


@tool
def resize_viewport(width: int,height: int,mobile: bool=False):
    if not (100<=width<=4096 and 100<=height<=4096):
        raise ValueError("Viewport out of range")
    return page().call("Emulation.setDeviceMetricsOverride",width=width,height=height,mobile=mobile,deviceScaleFactor=1)


def node(p,selector,expr):
    return p.js("(()=>{const e=document.querySelector("+json.dumps(selector)+");if(!e)throw Error('Missing element');return "+expr+"})()")


@tool
def screenshot(fullPage: bool=False,selector: str=""):
    p=page()
    params={"format":"png","captureBeyondViewport":bool(selector or fullPage)}
    if selector:
        params["clip"]=node(p,selector,"(()=>{const r=e.getBoundingClientRect();return {x:r.x+scrollX,y:r.y+scrollY,width:r.width,height:r.height,scale:1}})()")
    elif fullPage:
        params["clip"]=dict(p.call("Page.getLayoutMetrics")["cssContentSize"],scale=1)
    if "clip" in params and params["clip"]["width"]*params["clip"]["height"]>32000000:
        raise ValueError("Capture smaller region")
    return ImageContent(type="image",mimeType="image/png",data=p.call("Page.captureScreenshot",**params)["data"])


@tool
def get_dom_snapshot(selector: str="body"):
    return node(page(),selector,"""(()=>{const copy=e.cloneNode(true);
    copy.querySelectorAll('script,style,input,textarea,iframe,object').forEach(x=>x.remove());
    for(const n of [copy,...copy.querySelectorAll('*')])for(const a of [...n.attributes])
    if(!['id','class','role','aria-label'].includes(a.name))n.removeAttribute(a.name);
    return copy.outerHTML.slice(0,64000)})()""")


@tool
def get_computed_styles(selector: str):
    return node(page(),selector,"Object.fromEntries(Array.from(getComputedStyle(e),k=>[k,getComputedStyle(e).getPropertyValue(k)]))")


@tool
def click(selector: str):
    p=page()
    xy=node(p,selector,"(()=>{e.scrollIntoView({block:'center'});const r=e.getBoundingClientRect();return {x:r.x+r.width/2,y:r.y+r.height/2}})()")
    for kind in ("mousePressed","mouseReleased"):
        p.call("Input.dispatchMouseEvent",type=kind,button="left",clickCount=1,**xy)


@tool
def fill(selector: str,text: str):
    p=page()
    node(p,selector,"(()=>{if(e.type==='password'||e.type==='file')throw Error('Sensitive input');e.focus();e.select()})()")
    return p.call("Input.insertText",text=text)


@tool
def press_key(key: str):
    codes={"Enter":13,"Escape":27,"Tab":9,"Backspace":8,"ArrowLeft":37,"ArrowUp":38,"ArrowRight":39,"ArrowDown":40,"Delete":46}
    if key not in codes and len(key)!=1:
        raise ValueError("Unsupported key")
    p=page()
    for kind in ("keyDown","keyUp"):
        p.call("Input.dispatchKeyEvent",type=kind,key=key,windowsVirtualKeyCode=codes.get(key,ord(key[0].upper()[0])),text=key if len(key)==1 and kind=="keyDown" else "")


@tool
def scroll(x: int,y: int):
    return page().js(f"window.scrollBy({int(x)},{int(y)})")


@tool
def evaluate_js(expr: str):
    return page().js(expr)


@tool
def get_console_logs(level: str=""):
    return [row for row in page().events if row[0]=="console" and (not level or row[1]==level)]


@tool
def get_page_errors():
    return [row[2] for row in page().events if row[0]=="error"]


@tool
def get_failed_requests():
    return [row for row in page().events if row[0]=="request"]


@tool
def get_web_vitals():
    return page().js((Path(__file__).resolve().parents[2]/"src/dock/vitals.js").read_text(encoding="utf-8"))


if __name__=="__main__":
    server.run(transport="stdio")
