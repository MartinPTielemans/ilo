#include "browser_core/platform/native_hosts.h"

#include <windows.h>

#include <string>

#include "base/strings/utf_string_conversions.h"
#include "base/win/registry.h"

namespace browser_core::platform {

namespace {

constexpr const wchar_t* kBrowsers[] = {
    L"SOFTWARE\\Microsoft\\Edge\\NativeMessagingHosts",
    L"SOFTWARE\\BraveSoftware\\Brave-Browser\\NativeMessagingHosts",
    L"SOFTWARE\\Vivaldi\\NativeMessagingHosts",
};

}

base::FilePath FindOtherBrowsersNativeHost(const std::string& name) {
  std::wstring host = base::UTF8ToWide(name);
  for (HKEY root : {HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE}) {
    for (const wchar_t* browser : kBrowsers) {
      for (REGSAM view : {KEY_WOW64_32KEY, KEY_WOW64_64KEY}) {
        base::win::RegKey key;
        std::wstring manifest;
        if (key.Open(root, browser, KEY_QUERY_VALUE | view) == ERROR_SUCCESS &&
            key.OpenKey(host.c_str(), KEY_QUERY_VALUE | view) == ERROR_SUCCESS &&
            key.ReadValue(nullptr, &manifest) == ERROR_SUCCESS) {
          return base::FilePath(manifest);
        }
      }
    }
  }
  return base::FilePath();
}

}
