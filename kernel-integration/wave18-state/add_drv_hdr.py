from pathlib import Path
h=Path('/home/ubuntu/kernel2/rust/bindings/bindings_helper.h'); t=h.read_text()
adds=['#include "../../drivers/net/wireless/mediatek/mt76/mt76.h"','#include "../../drivers/net/wireless/intel/iwlwifi/iwl-drv.h"']
for a in adds:
    if a not in t: t=t.rstrip('\n')+'\n'+a+'\n'
h.write_text(t); print('ok')
