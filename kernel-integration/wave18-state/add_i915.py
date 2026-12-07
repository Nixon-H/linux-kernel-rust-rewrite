from pathlib import Path
h=Path('/home/ubuntu/kernel2/rust/bindings/bindings_helper.h'); t=h.read_text()
a='#include "../../drivers/gpu/drm/i915/i915_drv.h"'
if a not in t: h.write_text(t.rstrip('\n')+'\n'+a+'\n')
print('added')
