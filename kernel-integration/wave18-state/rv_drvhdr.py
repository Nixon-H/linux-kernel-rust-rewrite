from pathlib import Path
h=Path('/home/ubuntu/kernel2/rust/bindings/bindings_helper.h'); t=h.read_text()
t=t.replace('\n#include "../../drivers/net/wireless/mediatek/mt76/mt76.h"','').replace('\n#include "../../drivers/net/wireless/intel/iwlwifi/iwl-drv.h"','')
h.write_text(t); print('reverted headers')
