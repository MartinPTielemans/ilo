#ifndef BROWSER_CORE_AUTO_ARCHIVE_H_
#define BROWSER_CORE_AUTO_ARCHIVE_H_

#include <optional>

#include "base/time/time.h"

class Profile;

namespace browser_core {

void ScheduleAutoArchive();

void RegisterArchivePrefs();
void GiveArchiveDefault(Profile* profile);
void ArchiveDefaultRead();
std::optional<base::TimeDelta> ProfileArchiveAfter(Profile* profile);
bool SetProfileArchiveAfter(Profile* profile, std::optional<base::TimeDelta> after);
bool ProfileSortTabs(Profile* profile);
bool SetProfileSortTabs(Profile* profile, bool on);
bool ArchiveNoteShown();
void DismissArchiveNote();

}

#endif
