from pathlib import Path
p=Path('/home/ubuntu/kernel2/rust/Makefile'); t=p.read_text()
old='bindgen_c_flags_final = $(bindgen_c_flags_lto) -fno-builtin -D__BINDGEN__'
new=('bindgen_c_flags_final = $(bindgen_c_flags_lto) -fno-builtin -D__BINDGEN__ \\\n'
     '\t-I$(srctree)/drivers/gpu/drm/i915 -I$(srctree)/drivers/gpu/drm/i915/display')
if old in t and 'drivers/gpu/drm/i915' not in t:
    Path('/home/ubuntu/w18/rust-Makefile.bak').write_text(p.read_text())
    p.write_text(t.replace(old,new)); print('patched')
else: print('already' if 'drivers/gpu/drm/i915' in t else 'NOTFOUND')
