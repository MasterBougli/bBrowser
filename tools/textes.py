# python tools/textes.py : échappe les guillemets de lang/*.toml, puis signale les textes manquants, inconnus ou inutilisés.
import re,tomllib,sys
sys.stdout.reconfigure(encoding='utf-8')
d={}
for l in ('fr','en'):
    p=f'lang/{l}.toml'; t=open(p,encoding='utf-8',newline='').read().replace('\r\n','\n'); out=[];n=0
    for line in t.split('\n'):
        m=re.match(r'^(\w+) = "(.*)"$',line)
        if m:
            v=re.sub(r'(?<!\\)"',r'\\"',m[2]); v=re.sub(r'\\0',r'\\u0000',v)
            if v!=m[2]: n+=1
            line=f'{m[1]} = "{v}"'
        out.append(line)
    t='\n'.join(out); d[l]=tomllib.loads(t); open(p,'w',encoding='utf-8',newline='').write(t.replace('\n','\r\n')); print(l,len(d[l]),'textes,',n,'corriges')
ph=lambda s:sorted(set(re.findall(r'\{(\w*)\}',s)))
print('manquants',set(d['fr'])^set(d['en'])); print('accolades differentes',[(k,ph(d['fr'][k]),ph(d['en'][k])) for k in d['fr'] if k in d['en'] and ph(d['fr'][k])!=ph(d['en'][k])])
import glob
code=''.join(open(f,encoding='utf-8').read() for f in glob.glob('src/**/*.rs',recursive=True)); used=set(re.findall(r'tr!\(\s*"(\w+)"',code)); sl=set(x.replace('-','_') for f in glob.glob('ui/**/*.slint',recursive=True) for x in re.findall(r'\bT\.([a-z][\w-]*)',open(f,encoding='utf-8').read()))
print('cles inconnues',(used|sl)-set(d['fr'])); print('inutilisees',set(d['fr'])-used-sl-{'language'})
