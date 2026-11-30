#ifndef BROWSER_CORE_CRASH_REPORTS_H_
#define BROWSER_CORE_CRASH_REPORTS_H_

#include <string>

class Profile;

namespace browser_core::crash_reports {

void PlaceReports();

void ProfileStarted(Profile* profile);

void LeaveOutPages();

void LeaveOutFolders();

std::string CollectorHost();

bool Sending();
void SetSending(bool send);

void Started();

void Answer(bool send);

}

#endif
