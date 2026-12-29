"""Local integration of the actual MV3 folder in Chrome for Testing. All web traffic intercepted."""
from pathlib import Path
import os,tempfile,urllib.parse as up
from playwright.sync_api import sync_playwright
root=Path(__file__).resolve().parents[1]
extension=root/'extension'/'translate'
html="""<!DOCTYPE html><html lang=en><meta charset=utf-8>
<style>
body{background:#f5f6f2;padding:60px;font:20px/1.65 Georgia;color:#20373a}
article{max-width:770px;padding:48px 58px;background:white;margin:auto;border:1px solid #dde7e6;border-radius:18px}
small{font:bold 12px Arial;letter-spacing:2px;color:#138375}h1{font:600 36px Georgia;margin:20px 0 30px}
span{white-space:nowrap}#edge{position:fixed;bottom:4px;right:5px}::selection{background:#abead8}
</style><article><small>READING &nbsp; / &nbsp; 01</small><h1>How the web works</h1>
Every <span id=browser>browser</span> reads the code of a website and turns it into a page.
A <span id=light>lightweight</span> design can help older computers feel faster.
<p>Yesterday we <span id=ran>ran</span> a test on a laptop with limited memory.
<span id=unknown>The results surprised us</span>. <span id=next>We tried a new approach</span>.</p>
<p><span id=thank>Thank you</span> for reading.</p>
<p contenteditable id=edit>Private draft</p><div id=extra></div></article>
<span id=edge>hello</span><div style="height:2000px"></div></html>"""
with sync_playwright() as pw,tempfile.TemporaryDirectory() as profile:
    ctx=pw.chromium.launch_persistent_context(profile,headless=True,executable_path=os.getenv('CHROMIUM'),
       channel='chromium',ignore_default_args=['--disable-extensions'],viewport={'width':1060,'height':740},
       args=[f'--disable-extensions-except={extension}',f'--load-extension={extension}','--disable-background-networking'])
    requests=[]
    scenario={"mode":"ok"}
    stalled=[]
    def route(r):
        url=up.urlsplit(r.request.url)
        if url.path.startswith('/__test__/lex/'):
            path=extension/'lex'/Path(url.path).name
            return r.fulfill(path=path,content_type='application/octet-stream')
        if url.hostname=='api.mymemory.translated.net':
            requests.append(up.parse_qs(url.query))
            if scenario['mode']=='hold':stalled.append(r);return
            if scenario['mode']=='limit':return r.fulfill(status=429,headers={'Access-Control-Allow-Origin':'*'},body='Limit')
            if scenario['mode']=='fail':return r.abort()
            return r.fulfill(headers={'Access-Control-Allow-Origin':'*'},json={'responseStatus':200,'responseData':{'translatedText':'Kết quả khiến chúng tôi bất ngờ.'}})
        if url.hostname in ['example.test','passwords.google.com']:
            return r.fulfill(content_type='text/html',body=html)
        r.abort()
    ctx.route('**/*',route)
    if os.getenv('SCRIPT_ONLY'):
        print('MODE Headless Shell: MV3 message transport emulated. Actual JS, DOM and data. MyMemory mocked.')
        code='\n'.join(p.read_text() for p in (root/'tests/mock_bridge.js',extension/'worker.js',extension/'translate.js'))
        ctx.add_init_script('(()=>{'+code+'})();')
    else: print('MODE Chrome with unpacked MV3, MyMemory mocked.')
    page=ctx.pages[0]
    ctx.add_init_script(path=root/'src'/'guard.js')
    page.on('pageerror',lambda e:print('page error:',e))
    def load(url='https://example.test/'):
        page.goto(url)
        page.wait_for_timeout(180)
    def select(id):
        box=page.locator('#'+id).bounding_box()
        x,y=box['x'],box['y']+box['height']/2
        if page.evaluate('([x,y])=>document.elementFromPoint(x,y)?.hasAttribute("data-gio-card")',[x+1,y]):
            page.keyboard.press('Escape')
        page.mouse.move(x+1,y)
        page.mouse.down()
        page.mouse.move(x+box['width']-1,y,steps=6)
        page.mouse.up()
        page.wait_for_timeout(220)
    def a11y():
        return page.locator('body').evaluate('() => document.querySelector("[data-gio-card]")!==null')
    def expect(s):
        # A closed shadow root intentionally hides content from page JS.
        for i in range(25):
            if s in ax(): return
            page.wait_for_timeout(100)
        raise AssertionError((s,ax(),[x.url for x in ctx.service_workers]))
    def ax():return ' | '.join(n['name']['value'] for n in debug.send('Accessibility.getFullAXTree')['nodes'] if n.get('name',{}).get('value') and n['role']['value'] in ['StaticText','button'])
    def press(label):
        node=next(n for n in debug.send('Accessibility.getFullAXTree')['nodes'] if n.get('name',{}).get('value')==label and n['role']['value']=='button')
        box=debug.send('DOM.getBoxModel',{'backendNodeId':node['backendDOMNodeId']})['model']['content']
        page.mouse.click((box[0]+box[4])/2,(box[1]+box[5])/2)
        page.wait_for_timeout(220)
    debug=ctx.new_cdp_session(page)
    debug.send('Accessibility.enable')
    guard=(root/'src/safe_to_sleep.js').read_text()
    load()
    assert page.evaluate(guard)==0
    select('browser')
    expect('trình duyệt')
    expect('Ngoại tuyến')
    assert not requests and len(ctx.pages)==1
    print('PASS content script, selection, offline dictionary, no network or tab')
    if os.getenv('CAPTURE'):page.screenshot(path=os.environ['CAPTURE'])
    select('light');expect('nhẹ cân')
    select('ran');expect('ran → run');expect('chạy bộ')
    assert 'trình duyệt' not in ax()
    print('PASS inflection redirect and replacement')
    select('thank');expect('cảm ơn bạn')
    page.keyboard.press('Escape');assert not a11y()
    print('PASS phrase and Escape')
    select('edge');expect('xin chào')
    b=page.locator('[data-gio-card]').bounding_box()
    assert b['x']+b['width']<=1060 and b['y']+b['height']<=740
    print('PASS viewport bounds')
    select('edit');assert not a11y()
    page.locator('#edit').press_sequentially('test')
    assert page.evaluate(guard)==-1
    print('PASS editable and unsaved form guard')
    for attrs in ['type=password','autocomplete=one-time-code','autocomplete=cc-number']:
        page.locator('#extra').evaluate('(e,a)=>e.innerHTML="<input "+a+">"',attrs)
        select('browser');assert not a11y(),attrs
    print('PASS password, one-time code and card pages')
    load('https://passwords.google.com/')
    select('browser');assert not a11y()
    print('PASS vault excluded')
    load()
    page.evaluate("""()=>{const s=getSelection();s.selectAllChildren(document.getElementById('browser'));document.body.dispatchEvent(new PointerEvent('pointerup',{bubbles:true}))}""")
    page.wait_for_timeout(150)
    assert not a11y()
    print('PASS synthetic selection ignored')
    select('unknown');expect('Dịch một lần');assert not requests
    press('Dịch một lần');expect('Kết quả khiến')
    assert requests==[{'langpair':['en|vi'],'q':['The results surprised us']}] and len(ctx.pages)==1
    select('next');expect('Tự dịch vùng chọn');assert len(requests)==1
    print('PASS online single consent, mocked response in place')
    press('Tự dịch vùng chọn');expect('Tắt dịch tự động')
    select('unknown');expect('Kết quả khiến');assert len(requests)==3
    select('browser');expect('trình duyệt');assert len(requests)==3
    press('Tắt dịch tự động');assert not a11y()
    select('unknown');expect('Dịch một lần');assert len(requests)==3
    print('PASS temporary auto opt-in, offline-first and revocation')
    press('Tự dịch vùng chọn');expect('Tắt dịch tự động')
    page.mouse.click(40,40)
    page.evaluate("history.pushState({},'', '/article-2')")
    select('unknown');expect('Dịch một lần');assert len(requests)==4
    page.evaluate('scrollTo(0,200)');page.wait_for_timeout(200)
    assert not a11y() and page.evaluate(guard)==200 and len(ctx.pages)==1
    print('PASS navigation resets consent, scroll guard, no new tabs')
    load()
    scenario['mode']='hold'
    select('unknown');press('Dịch một lần')
    assert stalled
    select('browser');expect('trình duyệt')
    stalled.pop().fulfill(headers={'Access-Control-Allow-Origin':'*'},json={'responseStatus':200,'responseData':{'translatedText':'Stale response'}})
    page.wait_for_timeout(100);expect('trình duyệt');assert 'Stale response' not in ax()
    print('PASS stale online reply discarded')
    for mode,expected in [('limit','hết hạn mức'),('fail','Không nhận được')]:
        load()
        scenario['mode']=mode
        select('unknown');press('Dịch một lần');expect(expected)
        assert len(ctx.pages)==1
    print('PASS quota and offline responses stay in the card')
    load()
    page.evaluate("document.getElementById('unknown').textContent='hello browser world'")
    before=len(requests)
    select('unknown');expect('Tra từng từ ngoại tuyến')
    press('Tra từng từ ngoại tuyến');expect('trình duyệt');expect('xin chào')
    assert len(requests)==before
    print('PASS offline per-word breakdown without remote fallback')
    load()
    page.evaluate("document.getElementById('unknown').textContent='A'.repeat(501); document.getElementById('unknown').style.cssText='display:block;width:300px;white-space:normal;overflow-wrap:anywhere;font:9px/1 monospace'")
    before=len(requests)
    page.locator('#unknown').click(click_count=2)
    expect('500 byte');assert len(requests)==before
    print('PASS MyMemory byte limit')
    load()
    page.emulate_media(color_scheme='dark')
    page.set_viewport_size({'width':360,'height':620})
    select('edge');expect('xin chào')
    dark=page.locator('[data-gio-card]').bounding_box()
    assert dark['x']>=0 and dark['x']+dark['width']<=360 and dark['y']+dark['height']<=620
    print('PASS dark and narrow viewport')
    ctx.close()
