#ifndef BROWSER_CORE_CAST_DIALOG_H_
#define BROWSER_CORE_CAST_DIALOG_H_

#include <memory>
#include <string>
#include <vector>

#include "base/memory/weak_ptr.h"
#include "browser_core/public/browser_core.h"
#include "chrome/browser/ui/media_router/cast_dialog_controller.h"
#include "chrome/browser/ui/media_router/ui_media_sink.h"
#include "components/media_router/browser/media_router_dialog_controller.h"
#include "content/public/browser/web_contents_user_data.h"

namespace media_router {
class MediaRouterUI;
}

namespace browser_core {

class CastDialog : public media_router::MediaRouterDialogController,
                   public media_router::CastDialogController::Observer,
                   public content::WebContentsUserData<CastDialog> {
 public:
  static media_router::MediaRouterDialogController* For(content::WebContents* contents);
  static void Open(bc_id tab);
  static void Close();
  static void CloseFor(content::WebContents* contents);
  static void To(bc_id tab, const char* id);

  CastDialog(const CastDialog&) = delete;
  CastDialog& operator=(const CastDialog&) = delete;
  ~CastDialog() override;

  bool IsShowingMediaRouterDialog() const override;
  bool ShowMediaRouterDialogForPresentation(
      std::unique_ptr<media_router::StartPresentationContext> context) override;
  bool ShowMediaRouterDialog(
      media_router::MediaRouterDialogActivationLocation activation_location) override;

 private:
  friend class content::WebContentsUserData<CastDialog>;
  explicit CastDialog(content::WebContents* contents);

  void CreateMediaRouterDialog(
      media_router::MediaRouterDialogActivationLocation activation_location) override;
  void CloseMediaRouterDialog() override;

  void OnModelUpdated(const media_router::CastDialogModel& model) override;
  void OnCastingStarted() override;

  void ReportSoon();
  void Report();

  std::unique_ptr<media_router::MediaRouterUI> ui_;
  std::u16string header_;
  std::vector<media_router::UIMediaSink> sinks_;
  bool reporting_ = false;
  base::WeakPtrFactory<CastDialog> weak_factory_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

}

#endif
