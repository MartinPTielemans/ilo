#include "browser_core/platform/playready.h"

#include "base/win/windows_version.h"
#include "browser_core/public/browser_core.h"
#include "components/cdm/common/buildflags.h"

namespace browser_core::platform {

int PlayReadyNeeds() {
#if BUILDFLAG(ENABLE_PLAYREADY)
  if (base::win::GetVersion() < base::win::Version::WIN11) {
    return BC_PLAYREADY_WINDOWS_11;
  }
  if (base::win::OSInfo::IsRunningEmulatedOnArm64()) {
    return BC_PLAYREADY_X64;
  }
  return BC_PLAYREADY_HARDWARE;
#else
  return BC_PLAYREADY_NONE;
#endif
}

}
