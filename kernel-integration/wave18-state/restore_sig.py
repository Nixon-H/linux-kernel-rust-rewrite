from pathlib import Path
patch=Path('/home/ubuntu/zcode-parallel/kernel-integration/linux-7.3.7/0129-signature-rust.patch').read_text()
lines=patch.splitlines()
out=[]; grab=False
for l in lines:
    if l.startswith('+++ b/crypto/asymmetric_keys/signature_rust.rs'):
        grab=True; continue
    if grab:
        if l.startswith('diff --git') or (l.startswith('--- ') and not l.startswith('--- /dev/null')):
            break
        if l.startswith('+'):
            out.append(l[1:])
Path('/home/ubuntu/kernel2/crypto/asymmetric_keys/signature_rust.rs').write_text('\n'.join(out)+'\n')
print('restored',len(out),'lines')
