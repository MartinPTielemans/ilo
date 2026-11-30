#ifndef BROWSER_CORE_AUTOFILL_OFFER_H_
#define BROWSER_CORE_AUTOFILL_OFFER_H_

#include <memory>

#include "browser_core/public/browser_core.h"

namespace autofill {
class AutofillBubbleBase;
class SaveAddressBubbleController;
class SaveCardBubbleController;
}

namespace content {
class WebContents;
}

namespace browser_core {

class AutofillOffer {
 public:
  static autofill::AutofillBubbleBase* ShowAddress(
      content::WebContents* contents,
      std::unique_ptr<autofill::SaveAddressBubbleController> controller);
  static autofill::AutofillBubbleBase* ShowCard(content::WebContents* contents,
                                                autofill::SaveCardBubbleController* controller);
  static bool Answer(bc_id tab, int answer);
};

}

#endif
