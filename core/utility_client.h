#ifndef BROWSER_CORE_UTILITY_CLIENT_H_
#define BROWSER_CORE_UTILITY_CLIENT_H_

#include "chrome/utility/chrome_content_utility_client.h"

namespace browser_core {

class UtilityClient : public ChromeContentUtilityClient {
 public:
  UtilityClient();
  UtilityClient(const UtilityClient&) = delete;
  UtilityClient& operator=(const UtilityClient&) = delete;
  ~UtilityClient() override;

  void RegisterMainThreadServices(mojo::ServiceFactory& services) override;
};

}

#endif
