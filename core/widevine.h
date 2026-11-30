#ifndef BROWSER_CORE_WIDEVINE_H_
#define BROWSER_CORE_WIDEVINE_H_

#include <string>

namespace browser_core::widevine {

void Start();

void Stop();

bool MayUpdate(const std::string& component);

int State();

bool Loaded();

void Download();
void Remove();

}

#endif
