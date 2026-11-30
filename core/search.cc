#include "browser_core/search.h"

#include <memory>
#include <string>
#include <vector>

#include "base/callback_list.h"
#include "base/functional/bind.h"
#include "base/no_destructor.h"
#include "base/strings/string_util.h"
#include "base/strings/utf_string_conversions.h"
#include "base/supports_user_data.h"
#include "browser_core/search_default.h"
#include "browser_core/site_searches.h"
#include "chrome/browser/autocomplete/autocomplete_classifier_factory.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/profiles/profile_keyed_service_factory.h"
#include "chrome/browser/search_engines/template_url_service_factory.h"
#include "components/keyed_service/core/keyed_service.h"
#include "components/omnibox/browser/autocomplete_classifier.h"
#include "components/omnibox/browser/autocomplete_match.h"
#include "components/pref_registry/pref_registry_syncable.h"
#include "components/search_engines/template_url.h"
#include "components/search_engines/template_url_service.h"
#include "third_party/metrics_proto/omnibox_event.pb.h"

namespace browser_core {

namespace {

constexpr char16_t kNoSearch[] = u"nosearch";

struct SeedOnLoad : base::SupportsUserData::Data {
  base::CallbackListSubscription loaded;
};
constexpr char kSeedOnLoad[] = "browser_core.seed_site_searches";

class PrefsFactory : public ProfileKeyedServiceFactory {
 public:
  static PrefsFactory* GetInstance() {
    static base::NoDestructor<PrefsFactory> instance;
    return instance.get();
  }

  PrefsFactory() : ProfileKeyedServiceFactory("BrowserCoreSearch") {}

 private:
  std::unique_ptr<KeyedService> BuildServiceInstanceForBrowserContext(
      content::BrowserContext* context) const override {
    return nullptr;
  }

  void RegisterProfilePrefs(user_prefs::PrefRegistrySyncable* registry) override {
    RegisterSearchDefaultPrefs(registry);
    RegisterSiteSearchesPrefs(registry);
  }
};

TemplateURLService* LoadedEngines(Profile* profile) {
  TemplateURLService* engines = profile ? TemplateURLServiceFactory::GetForProfile(profile) : nullptr;
  return engines && engines->loaded() ? engines : nullptr;
}

bool IsChoice(TemplateURLService* engines, const TemplateURL* engine) {
  if (engine->keyword() == kNoSearch ||
      !(engines->ShowInDefaultList(engine) || IsGoogleChoice(*engine))) {
    return false;
  }
  return engine == engines->GetDefaultSearchProvider()
             ? engines->CanDefaultSearchProviderBeModifiedByUser()
             : engines->CanMakeDefault(engine);
}

void SeedOnceLoaded(Profile* profile) {
  if (TemplateURLService* engines = LoadedEngines(profile)) {
    SeedSiteSearches(profile->GetPrefs(), engines);
    AddGoogleChoice(profile->GetPrefs(), engines);
  }
}

}

void RegisterSearchPrefs() {
  PrefsFactory::GetInstance();
}

void SetUpSearch(Profile* profile) {
  ForgetPickedDefault(profile->GetPrefs());
  TemplateURLService* engines = TemplateURLServiceFactory::GetForProfile(profile);
  if (!engines) {
    return;
  }
  engines->Load();
  if (profile->IsOffTheRecord()) {
    return;
  }
  if (engines->loaded()) {
    SeedOnceLoaded(profile);
    return;
  }
  auto wait = std::make_unique<SeedOnLoad>();
  wait->loaded =
      engines->RegisterOnLoadedCallback(base::BindOnce(&SeedOnceLoaded, base::Unretained(profile)));
  profile->SetUserData(kSeedOnLoad, std::move(wait));
}

GURL TypedUrl(Profile* profile, std::string_view text) {
  AutocompleteMatch match;
  AutocompleteClassifierFactory::GetForProfile(profile)->Classify(
      base::UTF8ToUTF16(text), false, false,
      metrics::OmniboxEventProto::OTHER, &match, nullptr);
  if (AutocompleteMatch::IsSearchType(match.type)) {
    if (GURL url = TypedWithScheme(text); url.is_valid()) {
      return url;
    }
  }
  return match.destination_url;
}

GURL TypedWithScheme(std::string_view text) {
  const GURL url(base::TrimWhitespaceASCII(text, base::TRIM_ALL));
  return url.is_valid() && url.SchemeIsHTTPOrHTTPS() ? url : GURL();
}

GURL SearchUrl(Profile* profile, const std::u16string& keyword, std::string_view text) {
  TemplateURLService* engines = TemplateURLServiceFactory::GetForProfile(profile);
  const TemplateURL* engine = !engines         ? nullptr
                              : keyword.empty() ? engines->GetDefaultSearchProvider()
                                                : engines->GetTemplateURLForKeyword(keyword);
  if (!engine) {
    return GURL();
  }
  return GURL(engine->url_ref().ReplaceSearchTerms(
      TemplateURLRef::SearchTermsArgs(base::UTF8ToUTF16(text)), engines->search_terms_data()));
}

std::string DefaultEngineChoices(Profile* profile) {
  TemplateURLService* engines = LoadedEngines(profile);
  std::string choices;
  if (!engines) {
    return choices;
  }
  std::string google;
  for (const TemplateURL* engine : engines->GetTemplateURLs()) {
    if (IsChoice(engines, engine)) {
      (IsGoogleChoice(*engine) ? google : choices) += base::UTF16ToUTF8(engine->keyword()) + '\t' +
                                                    base::UTF16ToUTF8(engine->short_name()) + '\n';
    }
  }
  return choices + google;
}

std::u16string DefaultEngine(Profile* profile) {
  TemplateURLService* engines = LoadedEngines(profile);
  const TemplateURL* engine = engines ? engines->GetDefaultSearchProvider() : nullptr;
  return engine ? engine->keyword() : std::u16string();
}

bool SetDefaultEngine(Profile* profile, const std::u16string& keyword) {
  TemplateURLService* engines = LoadedEngines(profile);
  TemplateURL* engine = engines ? engines->GetTemplateURLForKeyword(keyword) : nullptr;
  if (!engine || !IsChoice(engines, engine)) {
    return false;
  }
  engines->SetUserSelectedDefaultSearchProvider(engine);
  return true;
}

}
