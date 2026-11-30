#include "browser_core/autofill_offer.h"

#include <map>
#include <string>
#include <utility>
#include <vector>

#include "base/functional/bind.h"
#include "base/memory/raw_ptr.h"
#include "base/no_destructor.h"
#include "base/strings/string_util.h"
#include "base/strings/utf_string_conversions.h"
#include "base/task/single_thread_task_runner.h"
#include "browser_core/agent_autofill.h"
#include "browser_core/host.h"
#include "browser_core/tab.h"
#include "chrome/browser/ui/autofill/autofill_bubble_base.h"
#include "chrome/browser/ui/autofill/payments/save_card_bubble_controller.h"
#include "chrome/browser/ui/autofill/payments/save_card_ui.h"
#include "chrome/browser/ui/autofill/save_address_bubble_controller.h"
#include "components/autofill/core/browser/data_model/payments/credit_card.h"
#include "components/autofill/core/browser/ui/payments/payments_ui_closed_reasons.h"
#include "components/url_formatter/elide_url.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents.h"

namespace browser_core {

namespace {

using autofill::PaymentsUiClosedReason;

class Offer : public autofill::AutofillBubbleBase {
 public:
  Offer(bc_id tab, std::unique_ptr<autofill::SaveAddressBubbleController> address)
      : tab_(tab), address_(std::move(address)) {}
  Offer(bc_id tab, autofill::SaveCardBubbleController* card) : tab_(tab), card_(card) {}

  void Hide() override { Close(PaymentsUiClosedReason::kNotInteracted); }
  bool IsMouseHovered() const override { return false; }

  void Answer(int answer) {
    const bool accept = answer == BC_OFFER_ACCEPT;
    if (address_ && !closed_) {
      if (accept) {
        address_->OnUserDecision(autofill::AutofillClient::AddressPromptUserDecision::kAccepted,
                                 address_->GetAutofillProfile());
      } else {
        address_->OnUserDecision(address_->GetCancelCallbackValue(), std::nullopt);
      }
    }
    if (card_ && !closed_ && accept) {
      card_->OnSaveButton({});
    }
    Close(accept ? PaymentsUiClosedReason::kAccepted : PaymentsUiClosedReason::kCancelled);
  }

  void Report(const std::string& site) const;

 private:
  void Close(PaymentsUiClosedReason reason);

  const bc_id tab_;
  std::unique_ptr<autofill::SaveAddressBubbleController> address_;
  raw_ptr<autofill::SaveCardBubbleController> card_ = nullptr;
  bool closed_ = false;
};

std::map<bc_id, std::unique_ptr<Offer>>& Offers() {
  static base::NoDestructor<std::map<bc_id, std::unique_ptr<Offer>>> offers;
  return *offers;
}

void Changed(bc_id tab) {
  base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(
                     [](bc_id tab) {
                       if (!Host().tab_offer_changed) {
                         return;
                       }
                       auto found = Offers().find(tab);
                       content::WebContents* contents = Tab::FromId(tab);
                       if (found == Offers().end() || !contents) {
                         Host().tab_offer_changed(Host().context, tab, nullptr);
                         return;
                       }
                       const std::string site =
                           base::UTF16ToUTF8(url_formatter::FormatOriginForSecurityDisplay(
                               contents->GetPrimaryMainFrame()->GetLastCommittedOrigin(),
                               url_formatter::SchemeDisplay::OMIT_HTTP_AND_HTTPS));
                       found->second->Report(site);
                     },
                     tab));
}

void Drop(bc_id tab, const Offer* offer) {
  auto found = Offers().find(tab);
  if (found == Offers().end() || found->second.get() != offer) {
    return;
  }
  base::SingleThreadTaskRunner::GetCurrentDefault()->DeleteSoon(FROM_HERE,
                                                                std::move(found->second));
  Offers().erase(found);
  Changed(tab);
}

autofill::AutofillBubbleBase* Add(bc_id tab, std::unique_ptr<Offer> offer) {
  Offer* shown = offer.get();
  if (auto found = Offers().find(tab); found != Offers().end()) {
    found->second->Hide();
  }
  Offers()[tab] = std::move(offer);
  Changed(tab);
  return shown;
}

void Offer::Close(PaymentsUiClosedReason reason) {
  if (!std::exchange(closed_, true)) {
    if (address_) {
      address_->OnBubbleClosed();
    }
    if (card_) {
      card_->OnBubbleClosed(reason);
    }
  }
  Drop(tab_, this);
}

void Offer::Report(const std::string& site) const {
  std::vector<std::u16string> lines;
  std::u16string title, accept, decline;
  int kind = BC_OFFER_KIND_ADDRESS;
  if (address_) {
    title = address_->GetWindowTitle();
    lines = {address_->GetAddressSummary(), address_->GetProfileEmail(),
             address_->GetProfilePhone()};
    accept = address_->GetOkButtonLabel();
    decline = address_->GetNegativeButtonLabel();
  } else {
    kind = BC_OFFER_KIND_CARD;
    const autofill::CreditCard& card = card_->GetCard();
    title = card_->GetWindowTitle();
    lines = {card.CardNameAndLastFourDigits(),
             card.AbbreviatedExpirationDateForDisplay(true)};
    accept = card_->GetAcceptButtonText();
    decline = card_->GetDeclineButtonText();
  }
  std::erase_if(lines, [](const std::u16string& line) { return line.empty(); });
  const std::string details = base::UTF16ToUTF8(base::JoinString(lines, u"\n"));
  const std::string title8 = base::UTF16ToUTF8(title);
  const std::string accept8 = base::UTF16ToUTF8(accept);
  const std::string decline8 = base::UTF16ToUTF8(decline);
  const bc_offer reported = {
      .kind = kind,
      .title = title8.c_str(),
      .site = site.c_str(),
      .username = "",
      .usernames = nullptr,
      .username_count = 0,
      .password_length = 0,
      .accept = accept8.c_str(),
      .decline = decline8.c_str(),
      .never = "",
      .details = details.c_str(),
  };
  Host().tab_offer_changed(Host().context, tab_, &reported);
}

}

autofill::AutofillBubbleBase* AutofillOffer::ShowAddress(
    content::WebContents* contents,
    std::unique_ptr<autofill::SaveAddressBubbleController> controller) {
  const bc_id tab = Tab::IdOf(contents);
  if (!tab || IsAgentTab(contents)) {
    return nullptr;
  }
  return Add(tab, std::make_unique<Offer>(tab, std::move(controller)));
}

autofill::AutofillBubbleBase* AutofillOffer::ShowCard(
    content::WebContents* contents,
    autofill::SaveCardBubbleController* controller) {
  const bc_id tab = Tab::IdOf(contents);
  const autofill::PaymentsBubbleType type = controller->GetPaymentsBubbleType();
  const bool local = type == autofill::PaymentsBubbleType::kLocalSave ||
                     type == autofill::PaymentsBubbleType::kLocalCvcSave;
  if (!tab || !local || IsAgentTab(contents)) {
    return nullptr;
  }
  return Add(tab, std::make_unique<Offer>(tab, controller));
}

bool AutofillOffer::Answer(bc_id tab, int answer) {
  auto found = Offers().find(tab);
  if (found == Offers().end()) {
    return false;
  }
  found->second->Answer(answer);
  return true;
}

}
