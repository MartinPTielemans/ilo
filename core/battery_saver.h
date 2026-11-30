#ifndef BROWSER_CORE_BATTERY_SAVER_H_
#define BROWSER_CORE_BATTERY_SAVER_H_

namespace browser_core {

void InstallBatterySampler();

void WatchBatterySaver();

bool BatterySaverActive();

void TurnOffBatterySaverForNow();

bool BatterySaverEnabled();
void SetBatterySaverEnabled(bool enabled);

void SetBatteryForTesting(int percent, bool plugged);

}

#endif
