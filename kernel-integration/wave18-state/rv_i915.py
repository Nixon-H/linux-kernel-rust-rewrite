from pathlib import Path
h=Path('/home/ubuntu/kernel2/rust/bindings/bindings_helper.h'); t=h.read_text()
t=t.replace('#include "../../drivers/gpu/drm/i915/i915_drv.h"\n','')
h.write_text(t); print('reverted')
