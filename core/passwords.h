#ifndef BROWSER_CORE_PASSWORDS_H_
#define BROWSER_CORE_PASSWORDS_H_

#include <memory>
#include <string>
#include <vector>

#include "base/files/file_path.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/scoped_observation.h"
#include "browser_core/public/browser_core.h"
#include "chrome/browser/profiles/profile_observer.h"
#include "components/password_manager/core/browser/import/password_importer.h"
#include "components/password_manager/core/browser/ui/saved_passwords_presenter.h"

class GURL;
class Profile;

namespace browser_core {

class Passwords : public password_manager::SavedPasswordsPresenter::Observer,
                  public ProfileObserver {
 public:
  struct Login {
    std::string site;
    std::string username;
    bool never = false;
    std::string key;
  };

  static Passwords* Of(Profile* profile);
  static void Read(bc_id profile);
  static void Remove(bc_id profile,
                     const std::string& key,
                     const std::string& username,
                     bool never);
  static bool Import(bc_id profile, const base::FilePath& path);
  static std::vector<bc_login> ToC(const std::vector<Login>& logins);

  Passwords(const Passwords&) = delete;
  Passwords& operator=(const Passwords&) = delete;
  ~Passwords() override;

  bool ready() const { return ready_; }
  std::vector<Login> ForPage(const GURL& url);

 private:
  explicit Passwords(Profile* profile);

  std::vector<Login> All();

  void OnSavedPasswordsChanged(const password_manager::PasswordStoreChangeList& changes) override;
  void OnProfileWillBeDestroyed(Profile* profile) override;

  void StartImport();
  void Imported(const password_manager::ImportResults& results);

  void Changed();
  void Report();

  const raw_ptr<Profile> profile_;
  password_manager::SavedPasswordsPresenter presenter_;
  bool ready_ = false;
  bool read_ = false;
  base::FilePath import_path_;
  size_t conflicted_ = 0;
  std::unique_ptr<password_manager::PasswordImporter> importer_;
  base::ScopedObservation<Profile, ProfileObserver> profile_observation_{this};
  base::WeakPtrFactory<Passwords> weak_factory_{this};
};

}

#endif
