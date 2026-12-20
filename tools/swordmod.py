"""Read a SWORD zText module (a CrossWire .zip) with only the standard library: every verse slot in order.
Used by tools/add-notes.py (and for imports). Versification tables: SWORD's include/canon*.h, unchanged.
   verses(ZIP, CANON_DIR) -> (conf dict, [(osisBook, chapter, verse, raw OSIS text, book heading or None,
   chapter heading (the slot before verse 1) or None)])"""
import sys,zipfile,zlib,struct,re,io,collections
OSIS2USFM=dict(x.split(':') for x in '''Gen:GEN Exod:EXO Lev:LEV Num:NUM Deut:DEU Josh:JOS Judg:JDG Ruth:RUT 1Sam:1SA 2Sam:2SA 1Kgs:1KI 2Kgs:2KI 1Chr:1CH 2Chr:2CH Ezra:EZR Neh:NEH Esth:EST Job:JOB Ps:PSA Prov:PRO Eccl:ECC Song:SNG Isa:ISA Jer:JER Lam:LAM Ezek:EZK Dan:DAN Hos:HOS Joel:JOL Amos:AMO Obad:OBA Jonah:JON Mic:MIC Nah:NAM Hab:HAB Zeph:ZEP Hag:HAG Zech:ZEC Mal:MAL Matt:MAT Mark:MRK Luke:LUK John:JHN Acts:ACT Rom:ROM 1Cor:1CO 2Cor:2CO Gal:GAL Eph:EPH Phil:PHP Col:COL 1Thess:1TH 2Thess:2TH 1Tim:1TI 2Tim:2TI Titus:TIT Phlm:PHM Heb:HEB Jas:JAS 1Pet:1PE 2Pet:2PE 1John:1JN 2John:2JN 3John:3JN Jude:JUD Rev:REV Tob:TOB Jdt:JDT AddEsth:ESG Wis:WIS Sir:SIR Bar:BAR EpJer:LJE PrAzar:S3Y Sus:SUS Bel:BEL 1Macc:1MA 2Macc:2MA 3Macc:3MA 4Macc:4MA PrMan:MAN 1Esd:1ES 2Esd:2ES'''.split())
def canon(cdir,v):
    f={'kjv':'canon.h','nrsv':'canon_nrsv.h','nrsva':'canon_nrsva.h','calvin':'canon_calvin.h','vulg':'canon_vulg.h'}[v]
    src=open(f'{cdir}/{f}',encoding='utf-8',errors='replace').read()
    src=re.sub(r'//[^\n]*','',src); src=re.sub(r'/\*.*?\*/','',src,flags=re.S)
    def books(kind):
        m=re.search(r'sbook\s+'+kind+r'\w*\s*\[\]\s*=\s*\{(.*?)\};',src,re.S)
        if not m: return None
        return [(o,int(n)) for o,n in re.findall(r'\{\s*"[^"]*"\s*,\s*"([^"]+)"\s*,\s*"[^"]*"\s*,\s*(\d+)\s*\}',m.group(1)) ]
    ot,nt=books('otbooks'),books('ntbooks')
    if nt is None or ot is None:  # variant files may reuse KJV NT/OT
        base=canon(cdir,'kjv') if v!='kjv' else None
        ot=ot or base[0]; nt=nt or base[1]
    m=re.search(r'int\s+vm\w*\s*\[\]\s*=\s*\{(.*?)\};',src,re.S)
    vm=[int(x) for x in re.findall(r'\d+',m.group(1))]
    return ot,nt,vm
def conf(z):
    n=[x for x in z.namelist() if x.startswith('mods.d/') and x.endswith('.conf')][0]
    t=z.read(n).decode('utf-8','replace'); d={}
    for l in t.splitlines():
        if '=' in l and not l.startswith('['): k,v=l.split('=',1); d.setdefault(k.strip(),v.strip())
    return d
def verses(zpath,cdir):
    z=zipfile.ZipFile(zpath); c=conf(z); vs=c.get('Versification','KJV').lower()
    ot,nt,vm=canon(cdir,vs); dp=c['DataPath'].lstrip('./').rstrip('/')+'/'
    vi=0; out=[]
    for test,books in (('ot',ot),('nt',nt)):
        try: bzs=z.read(dp+test+'.bzs'); bzv=z.read(dp+test+'.bzv'); bzz=z.read(dp+test+'.bzz')
        except KeyError: vi+=sum(n for _,n in books); continue
        blocks=[struct.unpack('<III',bzs[i:i+12]) for i in range(0,len(bzs),12)]; cache={}
        def get(idx):
            if (idx+1)*10>len(bzv): return ''
            b,o,s=struct.unpack('<IIH',bzv[idx*10:idx*10+10])
            if s==0 or b>=len(blocks): return ''
            if b not in cache: bo,bs,_=blocks[b]; cache[b]=zlib.decompress(bzz[bo:bo+bs])
            return cache[b][o:o+s].decode('utf-8','replace')
        idx=2
        for osis,nch in books:
            head=get(idx); idx+=1
            for ch in range(nch):
                n=vm[vi]; vi+=1; chead=get(idx); idx+=1
                for v in range(n):
                    out.append((osis,ch+1,v+1,get(idx),head if (ch==0 and v==0) else None,chead if v==0 else None)); idx+=1
    return c,out
