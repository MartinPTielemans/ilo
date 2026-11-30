#ifndef BROWSER_CORE_PLATFORM_BATTERY_H_
#define BROWSER_CORE_PLATFORM_BATTERY_H_

#include <memory>

#include "base/power_monitor/battery_level_provider.h"
#include "base/power_monitor/sampling_event_source.h"

namespace browser_core::platform {

struct Battery {
  std::unique_ptr<base::SamplingEventSource> source;
  std::unique_ptr<base::BatteryLevelProvider> provider;
};
Battery OsBattery();

}

#endif
