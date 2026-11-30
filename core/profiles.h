#ifndef BROWSER_CORE_PROFILES_H_
#define BROWSER_CORE_PROFILES_H_

#include <optional>
#include <set>
#include <string>
#include <vector>

#include "base/files/file_path.h"
#include "base/functional/callback_forward.h"
#include "browser_core/public/browser_core.h"

class Profile;

namespace content {
class WebContents;
}

namespace browser_core {

Profile* StartProfile();
Profile* ProfileFor(const std::string& dir);
void ExpectProfiles(const std::set<std::string>& dirs,
                    base::RepeatingCallback<void(const std::string&, Profile*)> arrived);
void ForgetActiveProfiles();
bool ProfileExpected(const std::string& dir);
std::string HomeFor(const std::string& dir);
std::string DirOf(Profile* profile);
std::string DirOf(content::WebContents* contents);
void LoadProfiles(const std::set<std::string>& dirs, base::OnceClosure done);
void UseProfile(Profile* profile);
Profile* ProfileOrLoad(bc_id profile);
void ReleaseProfiles();
void ApplyAutoPictureInPicture();
enum class Everyday {
  kAskWhereToSave,
  kPageZoom,
  kNotificationPrompts,
  kThirdPartyCookies,
  kSpellCheck,
  kLanguages,
};
void ApplyEveryday(std::optional<Everyday> changed);
std::string EverydayLanguages();
bool ChromiumTakesLanguages(const std::string& languages);
Profile* StartPrivateSession(Profile* profile);
Profile* PrivateProfileOf(Profile* profile);
void EndPrivateSession(Profile* profile);

std::vector<bc_id> Profiles();
bc_id ProfileId(const std::string& dir);
std::string ProfileDir(bc_id profile);
base::FilePath ProfileFolder(bc_id profile);
std::string ProfileName(bc_id profile);
bool RenameProfile(bc_id profile, const std::string& name);
bc_id CreateProfile(const std::string& name, base::OnceCallback<void(Profile*)> made);
bool DeleteProfile(bc_id profile);

}

#endif
