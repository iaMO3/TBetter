//! Labels for controls specific to TBetter. The upstream catalog remains
//! the source of translations for shared controls, including the update prompts.
use tbetter_core::i18n::{find, language_code};

macro_rules! labels {
    ($($id:ident => $en:literal, $ar:literal, $fa:literal;)*) => {
        #[derive(Clone, Copy)]
        pub(super) enum Label { $($id,)* }

        impl Label {
            const ALL: &[Self] = &[$(Self::$id,)*];

            fn in_language(self, language: &str) -> &'static str {
                match self {
                    $(Self::$id => match language { "ar" => $ar, "fa" => $fa, "en" => $en, _ => find(language).map_or($en, |l| l.text($en)) },)*
                }
            }

            pub(super) fn text(self) -> &'static str {
                self.in_language(language_code())
            }
        }
    };
}

labels! {
    LastIdle => "Last idle sample (shell only) {} MiB.", "آخر قياس عند الخمول لواجهة النظام وحدها {} ميبيبايت.", "آخرین اندازه‌گیری در حالت بیکار برای پوسته به‌تنهایی {} مِبی‌بایت.";
    StartMemory => "Start can use up to 80 MiB while open.", "قد تستخدم قائمة ابدأ ما يصل إلى 80 ميبيبايت عند فتحها.", "منوی شروع در حالت باز می‌تواند تا ۸۰ مِبی‌بایت حافظه مصرف کند.";
    RetryBattery => "Battery unavailable. Click to retry.", "مستوى البطارية غير متاح. انقر لإعادة المحاولة.", "سطح باتری در دسترس نیست. برای تلاش دوباره کلیک کنید.";
    Calibrate => "Right-click to calibrate", "انقر بزر الفأرة الأيمن للمعايرة", "برای کالیبره کردن راست‌کلیک کنید";
    UsageMissing => "Usage unavailable", "بيانات الاستخدام غير متاحة", "اطلاعات مصرف در دسترس نیست";
    Estimate => "estimated", "تقديري", "تخمینی";
    BatteryNow => "Check battery now", "تحقّق من البطارية الآن", "اکنون باتری را بررسی کنید";
    PauseEstimate => "Pause estimate", "إيقاف التقدير مؤقتًا", "مکث در تخمین";
    ResumeEstimate => "Resume estimate", "استئناف التقدير", "ادامهٔ تخمین";
    SetEstimate => "Set estimate", "ضبط التقدير", "تنظیم تخمین";
    StopTiling => "Stop tiling", "إيقاف التجانب", "توقف چیدمان کاشی‌وار";
    Tile => "Tile windows", "تجانب النوافذ", "چیدمان کاشی‌وار پنجره‌ها";
    Cursors => "Accent cursors", "مؤشرات بلون التمييز", "نشانگرهای هم‌رنگ با پوسته";
    BarRadius => "Bar corner radius", "نصف قطر زوايا الشريط", "شعاع گوشه‌های نوار";
    Bluetooth => "Bluetooth", "بلوتوث", "بلوتوث";
    Camera => "Camera", "الكاميرا", "دوربین";
    Paging => "Smaller limits can increase paging.", "قد تزيد الحدود المنخفضة من ترحيل الصفحات.", "محدودیت کمتر ممکن است جابه‌جایی صفحات حافظه را افزایش دهد.";
    PlaybackRoom => "Extra room during playback", "ذاكرة إضافية أثناء التشغيل", "حافظهٔ بیشتر هنگام پخش";
    PlaybackHelp => "Allow 16 MB while media plays. Return to 12 MB when paused.", "السماح بـ 16 ميغابايت أثناء التشغيل والعودة إلى 12 عند الإيقاف المؤقت.", "هنگام پخش ۱۶ مگابایت و هنگام توقف ۱۲ مگابایت.";
    Custom => "Custom…", "مخصّص…", "سفارشی…";
    Day => "Day of month", "اليوم من الشهر", "روز ماه";
    Material => "Live blur or a fixed backdrop", "تمويه مباشر أو خلفية ثابتة", "تاری زنده یا پس‌زمینهٔ ثابت";
    FrostedGlass => "Frosted Glass", "زجاج مصنفر", "شیشهٔ مات";
    FrostedHint => "Uses live screen capture on the GPU", "يستخدم التقاط الشاشة مباشرة على معالج الرسوميات", "از ضبط زندهٔ صفحه روی پردازندهٔ گرافیکی استفاده می‌کند";
    Glow => "Dock edge glow", "توهج حواف شريط التطبيقات", "درخشش لبهٔ داک";
    TileHelp => "Drag a title bar to swap tiles. Resize an edge to move the divider.", "اسحب شريط العنوان لتبديل مواضع النوافذ. اسحب الحافة لتحريك الفاصل.", "برای جابه‌جایی پنجره‌ها نوار عنوان را بکشید. برای حرکت دادن جداکننده، لبه را بکشید.";
    FollowAI => "Follow the active AI", "تتبّع مساعد الذكاء الاصطناعي النشط", "دنبال کردن هوش مصنوعی فعال";
    GlassMenus => "Glass menus", "القوائم الزجاجية", "منوهای شیشه‌ای";
    Budget => "Idle memory budget", "حد الذاكرة عند الخمول", "سقف حافظه در حالت بیکار";
    Contrast => "Increase for stronger contrast", "زد القيمة لتحسين التباين", "برای کنتراست بیشتر، مقدار را افزایش دهید";
    Availability => "Items appear when available.", "تظهر العناصر عند توفّرها.", "موارد در صورت دسترسی نمایش داده می‌شوند.";
    Portrait => "Keep space on portrait screens", "احجز مساحة على الشاشات العمودية", "حفظ فضا در نمایشگرهای عمودی";
    LimitMemory => "Limit idle memory", "الحد من الذاكرة عند الخمول", "محدود کردن حافظه در حالت بیکار";
    PagingRisk => "Limits resident memory. May increase paging.", "يحد من الذاكرة المقيمة وقد يزيد من ترحيل صفحات الذاكرة.", "حافظهٔ مقیم را محدود می‌کند. ممکن است جابه‌جایی صفحات حافظه افزایش یابد.";
    MenuRadius => "Menu corner radius", "نصف قطر زوايا القوائم", "شعاع گوشه‌های منو";
    MenuOpacity => "Menu opacity", "عتامة القوائم", "میزان کدری منو";
    Bell => "Notification bell", "جرس الإشعارات", "زنگ اعلان‌ها";
    Privacy => "Privacy indicators", "مؤشرات الخصوصية", "نشانگرهای حریم خصوصی";
    Ring => "Ring logo", "شعار الحلقة", "نشان حلقه";
    NoOutline => "Set to 0% to remove the outline", "اضبط القيمة على 0٪ لإزالة الإطار", "برای حذف حاشیه روی ۰٪ تنظیم کنید";
    InlineApps => "Show apps under pins", "عرض التطبيقات أسفل العناصر المثبّتة", "نمایش برنامه‌ها زیر موارد سنجاق‌شده";
    AIHelp => "Switch the logo and usage on every screen when you change apps or tabs.", "بدّل الشعار وبيانات الاستخدام على كل الشاشات عند تغيير التطبيق أو علامة التبويب.", "هنگام تعویض برنامه یا زبانه، نشان و اطلاعات مصرف در همهٔ نمایشگرها تغییر کند.";
    MainDisplay => "Main display", "الشاشة الرئيسية", "نمایشگر اصلی";
    DisplayCount => "{} displays", "{} شاشات", "{} نمایشگر";
    HideFull => "Hide bar in fullscreen", "إخفاء الشريط في وضع ملء الشاشة", "مخفی کردن نوار در حالت تمام‌صفحه";
    HideFullHelp => "Off keeps the usual auto-hide setting for this screen", "عند الإيقاف، يُستخدم إعداد الإخفاء التلقائي المعتاد لهذه الشاشة", "در صورت خاموش بودن، تنظیم عادی پنهان‌سازی خودکار این نمایشگر اعمال می‌شود";
    FullHint => "Select a screen above to change how its bar behaves in fullscreen.", "اختر شاشة أعلاه لتغيير سلوك شريطها في وضع ملء الشاشة.", "برای تغییر رفتار نوار در حالت تمام‌صفحه، یک نمایشگر انتخاب کنید.";
    CheckUpdates => "Check for updates", "التحقق من وجود تحديثات", "بررسی به‌روزرسانی‌ها";
    TrayArrow => "Tray arrow", "سهم علبة النظام", "پیکان سینی سیستم";
    InlineHelp => "Turn off to open All apps in a separate list", "عطّل الخيار لفتح كل التطبيقات في قائمة منفصلة", "برای باز کردن همهٔ برنامه‌ها در فهرستی جداگانه، این گزینه را خاموش کنید";
    CursorHelp => "Use TBetter pointers across the desktop", "استخدم مؤشرات TBetter على سطح المكتب بأكمله", "استفاده از نشانگرهای TBetter در سراسر دسکتاپ";
    MenuHelp => "Use live glass for classic Windows menus and submenus", "استخدم الزجاج الحي لقوائم Windows الكلاسيكية وقوائمها الفرعية", "استفاده از شیشهٔ زنده برای منوها و زیرمنوهای کلاسیک ویندوز";
    Weekday => "Weekday", "يوم الأسبوع", "روز هفته";
}

fn english_for(shown: &str, language: &str) -> Option<&'static str> {
    if language == "en" {
        return None;
    }
    Label::ALL.iter().find(|label| label.in_language(language) == shown).map(|label| label.in_language("en"))
}

/// Keep settings discoverable by their English names after changing language.
pub(super) fn english(shown: &str) -> Option<&'static str> {
    english_for(shown, language_code())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localized_update_button_keeps_english_search_alias() {
        for lang in tbetter_core::i18n::locales().iter().filter(|l| l.code != "en") {
            let title = Label::CheckUpdates.in_language(lang.code);
            assert_ne!(title, "Check for updates", "{}", lang.code);
            assert_eq!(english_for(title, lang.code), Some("Check for updates"));
        }
    }

    #[test]
    fn enhanced_labels_have_both_rtl_translations_and_english_search_aliases() {
        for &label in Label::ALL {
            let en = label.in_language("en");
            assert!(!en.is_empty());
            for language in ["ar", "fa"] {
                let text = label.in_language(language);
                assert!(!text.is_empty() && text != en, "{en} / {language}");
                assert_eq!(english_for(text, language), Some(en));
            }
        }
    }
}
