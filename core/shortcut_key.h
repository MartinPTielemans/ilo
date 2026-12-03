#ifndef BROWSER_CORE_SHORTCUT_KEY_H_
#define BROWSER_CORE_SHORTCUT_KEY_H_

#include <optional>
#include <string>

#include "base/containers/flat_map.h"
#include "base/functional/function_ref.h"

namespace browser_core {

struct HeldKeys {
  bool shift = false;
  bool control = false;
  bool alt = false;
  bool meta = false;
};

enum class KeysPlatform { kMac, kWindows, kLinux };

bool SplitKeysHeld(const HeldKeys& held, KeysPlatform platform);
bool TabKeysHeld(const HeldKeys& held, KeysPlatform platform);

using LayoutKeys = base::flat_map<std::string, std::string>;

struct SplitLayout {
  SplitLayout() = default;
  explicit SplitLayout(LayoutKeys layout_keys);

  LayoutKeys keys;
  std::string by_place;
};

class SplitLayoutCache {
 public:
  const SplitLayout& For(const std::string& id, base::FunctionRef<LayoutKeys()> read);

 private:
  std::optional<std::string> id_;
  SplitLayout layout_;
};

std::string SplitKeyName(const std::string& code, const SplitLayout& layout);

using TabKeys = base::flat_map<std::string, std::string>;

TabKeys TabKeysOn(const LayoutKeys& shifted,
                  const LayoutKeys& with_command,
                  const LayoutKeys& with_command_shift);
std::string TabKeyName(const std::string& code, const TabKeys& tabs);

std::string ShortcutKeyName(const std::string& typed,
                            int windows_key_code,
                            const std::string& split_key,
                            const HeldKeys& held,
                            bool mac);

}

#endif
