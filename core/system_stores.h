#ifndef BROWSER_CORE_SYSTEM_STORES_H_
#define BROWSER_CORE_SYSTEM_STORES_H_

#include <set>
#include <string>
#include <vector>

#include "base/files/file_path.h"

class PrefRegistrySimple;
class PrefService;

namespace browser_core {

inline constexpr char kSystemStorePref[] = "browser_core.system_engine.store";

inline constexpr char kGivenStoresPref[] = "browser_core.system_engine.given_stores";

void RegisterGivenStores(PrefRegistrySimple* registry);

std::vector<std::string> GivenStores(const PrefService& local_state);
void SetGivenStores(PrefService& local_state, const std::vector<std::string>& ids);

std::string StoreNamedOnDisk(const base::FilePath& path);

std::set<std::string> StoresNamedOnDisk(const base::FilePath& folder);

std::vector<std::string> StoresUnnamed(const std::vector<std::string>& given,
                                       const std::set<std::string>& named);

inline constexpr char kOldStoresSweptPref[] = "browser_core.system_engine.old_stores_swept";

std::string OldStoreIdFor(const base::FilePath& path);

std::vector<base::FilePath> OldProfilePaths(const base::FilePath& folder, int profiles_created);

std::vector<std::string> OldStoresUnnamed(const std::vector<std::string>& listed,
                                          const base::FilePath& folder,
                                          int profiles_created,
                                          const std::set<std::string>& named,
                                          const std::set<base::FilePath>& present);

enum class OldStores {
  kMark,
  kNothing,
  kSweep,
};
OldStores OldStoresFor(bool new_local_state, bool swept);

}

#endif
