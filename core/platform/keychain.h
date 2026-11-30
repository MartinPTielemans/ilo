#ifndef BROWSER_CORE_PLATFORM_KEYCHAIN_H_
#define BROWSER_CORE_PLATFORM_KEYCHAIN_H_

#include <string>

#include "base/files/file_path.h"
#include "base/functional/callback_forward.h"

class Profile;

namespace browser_core::platform {

void NameKeychainItem();

std::string PasskeyKeychainGroup();

void DeletePasskeys(Profile* loaded, const base::FilePath& path, base::OnceClosure done);

}

#endif
