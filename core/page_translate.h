#ifndef BROWSER_CORE_PAGE_TRANSLATE_H_
#define BROWSER_CORE_PAGE_TRANSLATE_H_

#include <cstdint>
#include <set>
#include <string>
#include <string_view>

#include "base/memory/weak_ptr.h"
#include "base/scoped_observation.h"
#include "base/values.h"
#include "browser_core/public/browser_core.h"
#include "components/translate/core/browser/translate_driver.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents_observer.h"
#include "content/public/browser/web_contents_user_data.h"

namespace browser_core {

class PageTranslate : public content::WebContentsObserver,
                      public content::WebContentsUserData<PageTranslate>,
                      public translate::TranslateDriver::LanguageDetectionObserver {
 public:
  PageTranslate(const PageTranslate&) = delete;
  PageTranslate& operator=(const PageTranslate&) = delete;
  ~PageTranslate() override;

  void Read(uint64_t request);
  void Show(uint64_t request, std::string_view texts);
  void Revert();

  static void ReportNoTexts(bc_id tab, uint64_t request);

  void ObserveDriver();

 private:
  friend class content::WebContentsUserData<PageTranslate>;

  PageTranslate(content::WebContents* contents, bc_id tab);

  void Run(std::string_view op,
           uint64_t request,
           std::string_view texts,
           content::RenderFrameHost::JavaScriptResultCallback done);
  void Gathered(uint64_t request, base::Value texts);
  void ReportLanguage(const std::string& language);

  void PrimaryPageChanged(content::Page& page) override;
  void WebContentsDestroyed() override;

  void OnTranslateDriverDestroyed(translate::TranslateDriver* driver) override;
  void OnLanguageDetermined(const translate::LanguageDetectionDetails& details) override;

  const bc_id tab_;
  std::string language_;
  std::set<uint64_t> reading_;
  base::ScopedObservation<translate::TranslateDriver,
                          translate::TranslateDriver::LanguageDetectionObserver>
      driver_observation_{this};
  base::WeakPtrFactory<PageTranslate> weak_factory_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

}

#endif
