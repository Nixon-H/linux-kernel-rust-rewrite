#!/usr/bin/env python3
import sys,struct,hashlib

def parse(path):
 b=open(path,'rb').read()
 if b[:4]!=b'\x7fELF' or b[4]!=2 or b[5]!=1: raise ValueError('not elf64le')
 e_shoff=struct.unpack_from('<Q',b,0x28)[0]
 e_shentsize=struct.unpack_from('<H',b,0x3a)[0]
 e_shnum=struct.unpack_from('<H',b,0x3c)[0]
 e_shstrndx=struct.unpack_from('<H',b,0x3e)[0]
 secs=[]
 for i in range(e_shnum):
  off=e_shoff+i*e_shentsize
  sh=struct.unpack_from('<IIQQQQIIQQ',b,off)
  secs.append({'idx':i,'nameoff':sh[0],'type':sh[1],'flags':sh[2],'addr':sh[3],'offset':sh[4],'size':sh[5],'link':sh[6],'info':sh[7],'addralign':sh[8],'entsize':sh[9]})
 shstr=secs[e_shstrndx]
 base=shstr['offset']
 def name(n):
  end=b.index(b'\0',base+n)
  return b[base+n:end].decode()
 for s in secs:
  s['name']=name(s['nameoff'])
  if s['type']==8: s['data']=b'\0'*s['size']
  else: s['data']=b[s['offset']:s['offset']+s['size']]
 return b,secs

def main(a,b):
 ba,sa=parse(a);bb,sb=parse(b)
 da={s['name']:s for s in sa};db={s['name']:s for s in sb}
 same=[];diff=[];missing=[]
 for n in sorted(set(da)|set(db)):
  if n not in da or n not in db: missing.append((n,n in da,n in db));continue
  if da[n]['data']==db[n]['data'] and da[n]['type']==db[n]['type'] and da[n]['entsize']==db[n]['entsize']:
   same.append(n)
  else:
   x=da[n];y=db[n]
   diff.append((n,len(x['data']),len(y['data']),hashlib.sha256(x['data']).hexdigest()[:12],hashlib.sha256(y['data']).hexdigest()[:12],x['type'],y['type']))
 print('same sections:',' '.join(same))
 print('diff sections:')
 for x in diff: print(x)
 print('missing:',missing)
 print('whole sizes/hashes',len(ba),hashlib.sha256(ba).hexdigest(),len(bb),hashlib.sha256(bb).hexdigest())
main(sys.argv[1],sys.argv[2])
