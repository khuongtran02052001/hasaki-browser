"""Build the CC BY-SA 4.0 derivative. Usage: python tools/dictionary.py [thichhoc-dict root]."""
import gzip, hashlib, io, json, pathlib, re, sys, urllib.request, zipfile
ROOT = pathlib.Path(__file__).resolve().parents[1]
COMMIT = '4d6e92e8bcf8e3e762410c2b0a9f98fea8e62e5b'
SHA256 = '5d69e75737f26efaee113890bc4b9d3f3208c1ca29488568cf30bd3d12d9458e'
def source():
    if len(sys.argv)>1: return pathlib.Path(sys.argv[1])
    u='https://codeload.github.com/thichhoc-org/thichhoc-dict/zip/'+COMMIT
    b=urllib.request.urlopen(u, timeout=120).read()
    if hashlib.sha256(b).hexdigest()!=SHA256: raise ValueError('Unrecognized dictionary archive')
    return zipfile.Path(zipfile.ZipFile(io.BytesIO(b)))/('thichhoc-dict-'+COMMIT)
def norm(s):
    return ' '.join(s.lower().replace('’',"'").replace('–','-').replace('‑','-').split())
def compact(x): return json.dumps(x,ensure_ascii=False,separators=(',',':')).encode()
def build(src):
    bundle=ROOT/'extension'/'translate'
    out=bundle/'lex'
    out.mkdir(parents=True, exist_ok=True)
    for p in out.glob('*.bin'): p.unlink()
    (bundle/'ATTRIBUTION.txt').write_bytes(('Dữ liệu từ điển: Từ điển Anh–Việt thichhoc.com (thichhoc-dict),\n'
      'giấy phép CC BY-SA 4.0. https://creativecommons.org/licenses/by-sa/4.0/\n'
      'https://github.com/thichhoc-org/thichhoc-dict\nNguồn gốc: WordNet 3.1 (Princeton), CMUdict (CMU), Wiktionary.\n'
      'Đã chỉnh sửa dữ liệu. Chuẩn hóa, rút gọn, bổ sung ví dụ thông dụng, lập chỉ mục và nén theo khối.\n'
      'Nguồn '+COMMIT+'\n\n').encode()+(src/'dict-en-vi'/'LICENSE-DATA').read_bytes())
    data=src/'dict-en-vi'/'data'
    entries={}
    forms={}
    for f in sorted((data/'entries').iterdir(),key=lambda f:f.name):
        if not f.name.endswith('.jsonl'): continue
        for line in f.read_text(encoding='utf8').splitlines():
            if not line or line.startswith('//'): continue
            e=json.loads(line)
            k=norm(e['headword'])
            senses=[s.strip() for s in e.get('senses_vi',[]) if s.strip()][:3]
            if not senses or not k: continue
            rec=entries.setdefault(k,[e.get('pron') or '', []])
            if not rec[0]: rec[0]=e.get('pron') or ''
            rec[1].append([e['pos'],senses])
            for form in e.get('inflections',[]):
                a=norm(form)
                if a and a!=k: forms.setdefault(a,k)
    for word, note in {
      'thank you':'cảm ơn bạn','good morning':'chào buổi sáng','good night':'chúc ngủ ngon',
      'how are you':'bạn khỏe không','see you later':'hẹn gặp lại','hello world':'xin chào thế giới',
      'web browser':'trình duyệt web','machine learning':'học máy','deep learning':'học sâu',
      'source code':'mã nguồn','password manager':'trình quản lý mật khẩu',
      'sign in':'đăng nhập','sign out':'đăng xuất','sign up':'đăng ký','log in':'đăng nhập',
      'open source':'mã nguồn mở','as soon as possible':'sớm nhất có thể',
      'i':'tôi','you':'bạn','we':'chúng tôi, chúng ta','they':'họ','she':'cô ấy','he':'anh ấy',
      'the':'mạo từ xác định','a':'một, mạo từ không xác định','an':'một, mạo từ không xác định',
      'in':'trong, ở','to':'đến, tới','for':'cho, dành cho','from':'từ','of':'của',
      'and':'và','or':'hoặc','with':'với','this':'này, cái này','that':'đó, cái đó',
      'what':'gì, cái gì','where':'ở đâu','when':'khi nào','why':'tại sao','how':'như thế nào'
    }.items():
        entries.setdefault(word,['',[]])[1].insert(0,['', [note]])
    rows={**forms,**entries}
    # Match JS UTF-16 binary comparison, not the OS locale.
    keys=sorted(rows,key=lambda s:s.encode('utf-16be'))
    starts=[]; sizes=[]
    for i in range(0,len(keys),640):
        block=keys[i:i+640]
        raw=compact({k:rows[k] for k in block})
        sizes.append(len(raw))
        (out/f'{len(starts)}.bin').write_bytes(gzip.compress(raw,compresslevel=9,mtime=0))
        starts.append(block[0])
    index={'starts':starts, 'version':COMMIT, 'words':len(entries), 'keys':len(keys),'max_unpacked':max(sizes)}
    (out/'index.json').write_bytes(compact(index))
    print({k:v for k,v in index.items() if k!='starts'},'blocks',len(starts),'gzip bytes',sum(f.stat().st_size for f in out.glob('*.bin')))
if __name__=='__main__': build(source())
