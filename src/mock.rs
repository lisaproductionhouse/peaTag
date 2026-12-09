//! Dữ liệu giả lập cho giai đoạn dựng giao diện (chưa đọc HTML thật, chưa gọi API).
//! Tệp gốc viết bằng tiếng Anh. Bản dịch VI / ZH / JA của mỗi đoạn ở một trong 4 trạng thái:
//! khớp từ điển, cần dịch online, bỏ qua (tên riêng, thương hiệu) hoặc chưa có bản dịch.

use gpui::SharedString;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Vi,
    Zh,
    Ja,
}

impl Lang {
    /// Thứ tự hiển thị trên giao diện.
    pub const ALL: [Lang; 4] = [Lang::En, Lang::Vi, Lang::Zh, Lang::Ja];
    /// Ngôn ngữ của tệp gốc.
    pub const SOURCE: Lang = Lang::En;

    fn index(self) -> usize {
        self as usize
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "EN",
            Lang::Vi => "VI",
            Lang::Zh => "ZH",
            Lang::Ja => "JA",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Vi => "Tiếng Việt",
            Lang::Zh => "中文",
            Lang::Ja => "日本語",
        }
    }

    /// Mã dùng cho thuộc tính `lang` và hậu tố tên tệp.
    pub fn tag(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Vi => "vi",
            Lang::Zh => "zh",
            Lang::Ja => "ja",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStatus {
    Pending,
    Done,
    Error,
}

impl FileStatus {
    pub fn short_label(self) -> &'static str {
        match self {
            FileStatus::Pending => "Chờ",
            FileStatus::Done => "Xong",
            FileStatus::Error => "Lỗi",
        }
    }

    pub fn long_label(self) -> &'static str {
        match self {
            FileStatus::Pending => "Chờ xử lý",
            FileStatus::Done => "Đã xuất",
            FileStatus::Error => "Lỗi phân tích",
        }
    }
}

/// Thay đổi của một đoạn khi so bản mới với bản đã xuất (chế độ Cập nhật).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Same,
    Added,
    Modified,
    Removed,
}

/// Bản dịch của một đoạn sang một ngôn ngữ đích.
#[derive(Clone)]
pub enum Tr {
    /// Khớp từ điển có sẵn.
    Dict(SharedString),
    /// Lấy từ API dịch online.
    Online(SharedString),
    /// Giữ nguyên văn bản gốc (tên riêng, thương hiệu…).
    Skip,
    /// Chưa có bản dịch.
    Missing,
}

/// Trạng thái thực tế của một đoạn khi xuất sang một ngôn ngữ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrStatus {
    Source,
    Dict,
    Online,
    Skip,
    Missing,
}

fn d(text: impl Into<SharedString>) -> Tr {
    Tr::Dict(text.into())
}

fn o(text: impl Into<SharedString>) -> Tr {
    Tr::Online(text.into())
}

/// Một đoạn văn bản nằm trong một thẻ HTML.
#[derive(Clone)]
pub struct Segment {
    pub tag: &'static str,
    pub key: SharedString,
    source: SharedString,
    /// Bản dịch VI, ZH, JA.
    targets: [Tr; 3],
    /// Nội dung ở lần xuất trước (EN, VI, ZH, JA) nếu đoạn đã bị sửa.
    prev: Option<[SharedString; 4]>,
    pub change: Change,
}

impl Segment {
    pub fn source(&self) -> SharedString {
        self.source.clone()
    }

    /// Nội dung và trạng thái khi xuất sang `lang`. Đoạn chưa dịch tạm giữ văn bản gốc.
    /// Khi tắt API dịch online, các đoạn cần dịch online được tính là chưa dịch.
    pub fn output(&self, lang: Lang, online_api: bool) -> (SharedString, TrStatus) {
        let target = match lang {
            Lang::En => return (self.source(), TrStatus::Source),
            other => &self.targets[other.index() - 1],
        };
        match target {
            Tr::Dict(text) => (text.clone(), TrStatus::Dict),
            Tr::Online(text) if online_api => (text.clone(), TrStatus::Online),
            Tr::Skip => (self.source(), TrStatus::Skip),
            Tr::Online(_) | Tr::Missing => (self.source(), TrStatus::Missing),
        }
    }

    /// Nội dung ở lần xuất trước.
    pub fn prev_text(&self, lang: Lang, online_api: bool) -> SharedString {
        match &self.prev {
            Some(prev) => prev[lang.index()].clone(),
            None => self.output(lang, online_api).0,
        }
    }

    fn added(mut self) -> Self {
        self.change = Change::Added;
        self
    }

    fn removed(mut self) -> Self {
        self.change = Change::Removed;
        self
    }

    fn modified(mut self, en: &'static str, vi: &'static str, zh: &'static str, ja: &'static str) -> Self {
        self.change = Change::Modified;
        self.prev = Some([en.into(), vi.into(), zh.into(), ja.into()]);
        self
    }
}

fn seg(tag: &'static str, key: impl Into<SharedString>, en: impl Into<SharedString>, vi: Tr, zh: Tr, ja: Tr) -> Segment {
    Segment {
        tag,
        key: key.into(),
        source: en.into(),
        targets: [vi, zh, ja],
        prev: None,
        change: Change::Same,
    }
}

#[derive(Clone)]
pub struct MockFile {
    pub name: SharedString,
    pub dir: SharedString,
    pub size_kb: f32,
    pub status: FileStatus,
    pub updated: SharedString,
    pub error: Option<SharedString>,
    pub segments: Vec<Segment>,
}

impl MockFile {
    fn new(
        name: &'static str,
        dir: &'static str,
        size_kb: f32,
        status: FileStatus,
        updated: &'static str,
        segments: Vec<Segment>,
    ) -> Self {
        Self {
            name: name.into(),
            dir: dir.into(),
            size_kb,
            status,
            updated: updated.into(),
            error: None,
            segments,
        }
    }

    fn with_error(mut self, message: &'static str) -> Self {
        self.error = Some(message.into());
        self
    }

    pub fn rel_path(&self) -> String {
        if self.dir.is_empty() {
            self.name.to_string()
        } else {
            format!("{}/{}", self.dir, self.name)
        }
    }

    /// Đường dẫn tệp xuất: hậu tố ngôn ngữ (`pages/about.vi.html`)
    /// hoặc thư mục ngôn ngữ (`vi/pages/about.html`).
    pub fn output_path(&self, lang: Lang, suffix: bool) -> String {
        if !suffix {
            return format!("{}/{}", lang.tag(), self.rel_path());
        }
        let stem = self.name.trim_end_matches(".html").trim_end_matches(".htm");
        let file = format!("{stem}.{}.html", lang.tag());
        if self.dir.is_empty() {
            file
        } else {
            format!("{}/{file}", self.dir)
        }
    }

    /// (thêm, sửa, xoá) trong chế độ Cập nhật.
    pub fn change_counts(&self) -> (usize, usize, usize) {
        let mut counts = (0, 0, 0);
        for segment in &self.segments {
            match segment.change {
                Change::Added => counts.0 += 1,
                Change::Modified => counts.1 += 1,
                Change::Removed => counts.2 += 1,
                Change::Same => {}
            }
        }
        counts
    }
}

/// Bộ tệp mẫu hiển thị khi mở ứng dụng.
pub fn sample_files() -> Vec<MockFile> {
    vec![
        MockFile::new("index.html", "", 18.6, FileStatus::Done, "2 giờ trước", vec![
            seg("title", "home.title", "Pea Studio – Home",
                d("Pea Studio – Trang chủ"), d("Pea Studio – 首页"), d("Pea Studio – ホーム")),
            seg("h1", "home.hero.title", "Publish multilingual content in minutes",
                d("Xuất bản nội dung đa ngôn ngữ trong vài phút"), o("几分钟内发布多语言内容"), o("数分で多言語コンテンツを公開"))
                .modified("Publish multilingual content with ease", "Xuất bản nội dung đa ngôn ngữ thật dễ dàng", "轻松发布多语言内容", "多言語コンテンツを簡単に公開"),
            seg("p", "home.hero.desc", "peaTag tags your pages, extracts strings and keeps translations in sync across your whole site.",
                o("peaTag tự gắn thẻ, tách chuỗi và đồng bộ bản dịch cho toàn bộ website của bạn."), d("peaTag 自动为整个网站添加标签、提取字符串并同步翻译。"), Tr::Missing),
            seg("button", "home.hero.cta", "Try it free",
                d("Dùng thử miễn phí"), d("免费试用"), d("無料で試す")),
            seg("a", "home.hero.demo", "Watch the intro video",
                Tr::Missing, o("观看介绍视频"), Tr::Missing).added(),
            seg("h2", "home.features.title", "Why peaTag?",
                d("Vì sao chọn peaTag?"), d("为什么选择 peaTag？"), d("peaTag を選ぶ理由")),
            seg("li", "home.features.fast", "Process hundreds of pages in a single run",
                d("Xử lý hàng trăm trang trong một lần chạy"), o("一次运行即可处理数百个页面"), o("一度の実行で数百ページを処理")),
            seg("li", "home.features.safe", "Keeps your original HTML structure and formatting",
                o("Giữ nguyên cấu trúc và định dạng HTML gốc"), d("保留原始 HTML 结构和格式"), Tr::Missing),
            seg("li", "home.features.compare", "Compare old and new versions side by side",
                Tr::Missing, Tr::Missing, Tr::Missing).added(),
            seg("small", "home.footer.brand", "© 2026 Pea Studio", Tr::Skip, Tr::Skip, Tr::Skip),
            seg("p", "home.promo", "Summer offer: 30% off annual plans",
                d("Ưu đãi mùa hè: giảm 30% gói năm"), d("夏季优惠：年度套餐七折"), d("夏季キャンペーン：年間プラン30%オフ")).removed(),
        ]),
        MockFile::new("about.html", "pages", 9.4, FileStatus::Pending, "35 phút trước", vec![
            seg("title", "about.title", "About – Pea Studio",
                d("Giới thiệu – Pea Studio"), d("关于我们 – Pea Studio"), d("会社概要 – Pea Studio")),
            seg("h1", "about.heading", "We are Pea Studio",
                d("Chúng tôi là Pea Studio"), d("我们是 Pea Studio"), o("私たちは Pea Studio です")),
            seg("p", "about.mission", "Our mission is to help businesses reach customers worldwide in their own language.",
                o("Sứ mệnh của chúng tôi là giúp doanh nghiệp tiếp cận khách hàng toàn cầu bằng chính ngôn ngữ của họ."), o("我们的使命是帮助企业用客户自己的语言触达全球客户。"), Tr::Missing)
                .modified("Our mission is to bring local products to the world.", "Sứ mệnh của chúng tôi là đưa sản phẩm địa phương ra thế giới.", "我们的使命是让本地产品走向世界。", "私たちの使命は、地域の製品を世界へ届けることです。"),
            seg("h2", "about.team", "Our team",
                d("Đội ngũ"), d("我们的团队"), d("チーム紹介")),
            seg("p", "about.team.desc", "12 engineers and translators based in Hanoi and Ho Chi Minh City.",
                d("12 kỹ sư và biên dịch viên làm việc tại Hà Nội và TP. Hồ Chí Minh."), Tr::Missing, o("ハノイとホーチミン市を拠点とする12名のエンジニアと翻訳者。")),
            seg("a", "about.careers", "See open positions",
                Tr::Missing, o("查看在招职位"), Tr::Missing).added(),
        ]),
        MockFile::new("products.html", "pages", 14.2, FileStatus::Pending, "1 giờ trước", vec![
            seg("title", "products.title", "Products – Pea Studio",
                d("Sản phẩm – Pea Studio"), d("产品 – Pea Studio"), d("製品 – Pea Studio")),
            seg("h1", "products.heading", "A toolkit for content teams",
                d("Bộ công cụ cho đội nội dung"), o("为内容团队打造的工具套件"), o("コンテンツチームのためのツールキット")),
            seg("h3", "products.desktop", "peaTag Desktop", Tr::Skip, Tr::Skip, Tr::Skip),
            seg("p", "products.desktop.desc", "Tag and export multilingual HTML right on your computer.",
                d("Gắn thẻ và xuất HTML đa ngôn ngữ ngay trên máy tính của bạn."), d("在您的电脑上直接为 HTML 添加标签并导出多语言版本。"), Tr::Missing),
            seg("h3", "products.cloud", "peaTag Cloud", Tr::Skip, Tr::Skip, Tr::Skip),
            seg("p", "products.cloud.desc", "Your whole team updates translations in real time.",
                o("Cả nhóm cùng cập nhật bản dịch theo thời gian thực."), Tr::Missing, Tr::Missing)
                .modified("Store translations in the cloud.", "Lưu trữ bản dịch trên đám mây.", "在云端存储翻译。", "翻訳をクラウドに保存します。"),
            seg("button", "products.cta", "Compare plans",
                d("So sánh các gói"), d("比较套餐"), d("プランを比較")),
        ]),
        MockFile::new("pricing.html", "pages", 7.8, FileStatus::Done, "Hôm qua", vec![
            seg("title", "pricing.title", "Pricing – Pea Studio",
                d("Bảng giá – Pea Studio"), d("价格 – Pea Studio"), d("料金 – Pea Studio")),
            seg("h1", "pricing.heading", "Simple, transparent pricing",
                d("Bảng giá đơn giản, minh bạch"), d("简单透明的价格"), d("シンプルで明快な料金体系")),
            seg("h3", "pricing.free", "Free",
                d("Miễn phí"), d("免费版"), d("無料プラン")),
            seg("p", "pricing.free.desc", "Up to 20 pages, 2 languages.",
                d("Tối đa 20 trang, 2 ngôn ngữ."), d("最多 20 个页面，2 种语言。"), o("最大20ページ、2言語まで。")),
            seg("h3", "pricing.pro", "Pro", Tr::Skip, Tr::Skip, Tr::Skip),
            seg("p", "pricing.pro.desc", "Unlimited pages, 4 languages, priority support.",
                d("Không giới hạn trang, 4 ngôn ngữ, hỗ trợ ưu tiên."), o("页面不限，4 种语言，优先支持。"), Tr::Missing)
                .modified("Unlimited pages and languages.", "Không giới hạn trang và ngôn ngữ.", "页面和语言均不限。", "ページ数・言語数ともに無制限。"),
            seg("button", "pricing.cta", "Upgrade now",
                d("Nâng cấp ngay"), d("立即升级"), d("今すぐアップグレード")),
        ]),
        MockFile::new("contact.html", "pages", 6.1, FileStatus::Error, "3 giờ trước", vec![
            seg("title", "contact.title", "Contact – Pea Studio",
                d("Liên hệ – Pea Studio"), d("联系我们 – Pea Studio"), d("お問い合わせ – Pea Studio")),
            seg("h1", "contact.heading", "Get in touch",
                d("Liên hệ với chúng tôi"), d("联系我们"), d("お問い合わせ")),
            seg("p", "contact.desc", "Our support team replies within 24 business hours.",
                o("Đội hỗ trợ phản hồi trong vòng 24 giờ làm việc."), Tr::Missing, Tr::Missing),
            seg("label", "contact.email", "Your email",
                d("Email của bạn"), d("您的邮箱"), d("メールアドレス")),
            seg("button", "contact.send", "Send message",
                d("Gửi tin nhắn"), d("发送消息"), o("メッセージを送信")),
        ])
        .with_error("Thẻ <form> ở dòng 42 chưa được đóng. Đóng thẻ rồi nạp lại tệp để peaTag phân tích đầy đủ."),
        MockFile::new("introducing-peatag.html", "blog", 11.3, FileStatus::Pending, "10 phút trước", vec![
            seg("title", "blog.launch.title", "Introducing peaTag 1.0 – Blog",
                d("Ra mắt peaTag 1.0 – Blog"), d("peaTag 1.0 正式发布 – 博客"), o("peaTag 1.0 リリース – ブログ")),
            seg("h1", "blog.launch.heading", "peaTag 1.0 is here",
                d("peaTag 1.0 chính thức ra mắt"), d("peaTag 1.0 正式发布"), o("peaTag 1.0 登場")),
            seg("small", "blog.launch.meta", "Posted on Dec 2, 2026, 4 min read",
                o("Đăng ngày 02/12/2026, đọc trong 4 phút"), o("发布于 2026年12月2日，阅读约 4 分钟"), Tr::Missing),
            seg("p", "blog.launch.intro", "After 8 months of testing with 40 businesses, we're releasing version 1.0.",
                d("Sau 8 tháng thử nghiệm cùng 40 doanh nghiệp, chúng tôi phát hành phiên bản 1.0."), Tr::Missing, Tr::Missing),
            seg("h2", "blog.launch.new", "What's new?",
                d("Có gì mới?"), d("有哪些新功能？"), d("新機能")),
            seg("li", "blog.launch.new.update", "Update mode only processes what changed",
                Tr::Missing, Tr::Missing, Tr::Missing).added(),
            seg("li", "blog.launch.new.ja", "Japanese language support",
                d("Hỗ trợ tiếng Nhật"), d("支持日语"), d("日本語に対応")),
        ]),
        MockFile::new("faq.html", "pages", 8.9, FileStatus::Pending, "5 phút trước", vec![
            seg("title", "faq.title", "FAQ – Pea Studio",
                d("Hỏi đáp – Pea Studio"), d("常见问题 – Pea Studio"), d("よくある質問 – Pea Studio")),
            seg("h1", "faq.heading", "Frequently asked questions",
                d("Câu hỏi thường gặp"), d("常见问题"), d("よくある質問")),
            seg("h3", "faq.q1", "Does peaTag change my HTML?",
                d("peaTag có thay đổi mã HTML của tôi không?"), o("peaTag 会修改我的 HTML 吗？"), o("peaTag は HTML を変更しますか？")),
            seg("p", "faq.a1", "No. peaTag only adds data-pt attributes; the original structure stays intact.",
                o("Không. peaTag chỉ thêm thuộc tính data-pt, cấu trúc gốc được giữ nguyên."), Tr::Missing, Tr::Missing),
            seg("h3", "faq.q2", "Which languages can I export?",
                d("Tôi có thể xuất những ngôn ngữ nào?"), d("可以导出哪些语言？"), o("どの言語で書き出せますか？")),
            seg("p", "faq.a2", "English, Vietnamese, Chinese and Japanese.",
                d("Tiếng Anh, tiếng Việt, tiếng Trung và tiếng Nhật."), o("英语、越南语、中文和日语。"), Tr::Missing)
                .modified("English, Vietnamese and Chinese.", "Tiếng Anh, tiếng Việt và tiếng Trung.", "英语、越南语和中文。", "英語、ベトナム語、中国語。"),
        ]),
    ]
}

const EXTRA_NAMES: [&str; 5] = ["careers.html", "partners.html", "events.html", "privacy.html", "terms.html"];

/// Tệp mẫu được thêm khi bấm Chọn tệp (giả lập hộp thoại chọn tệp).
pub fn extra_sample(n: usize) -> MockFile {
    let base = EXTRA_NAMES[n % EXTRA_NAMES.len()];
    let name = if n < EXTRA_NAMES.len() {
        base.to_string()
    } else {
        base.replace(".html", &format!("-{}.html", n / EXTRA_NAMES.len() + 1))
    };
    generated(name, "pages".to_string(), 5.0 + (n % 7) as f32 * 1.7)
}

/// Tệp thật được kéo thả vào: chỉ lấy tên, nội dung vẫn là dữ liệu giả lập.
pub fn from_dropped(name: String, dir: String) -> MockFile {
    let size_kb = 4.0 + (name.len() % 9) as f32 * 2.3;
    generated(name, dir, size_kb)
}

fn generated(name: String, dir: String, size_kb: f32) -> MockFile {
    let stem = name.trim_end_matches(".html").trim_end_matches(".htm").to_string();
    let segments = vec![
        seg("title", format!("{stem}.title"), format!("{stem} – Pea Studio"), Tr::Skip, Tr::Skip, Tr::Skip),
        seg("h1", format!("{stem}.heading"), format!("Content of “{stem}”"),
            d(format!("Nội dung trang “{stem}”")), o(format!("“{stem}” 页面内容")), Tr::Missing),
        seg("p", format!("{stem}.note"), "This is mock content. peaTag will read the real file in a later step.",
            d("Đây là nội dung giả lập. peaTag sẽ đọc tệp thật ở bước sau."), Tr::Missing, Tr::Missing).added(),
        seg("button", format!("{stem}.cta"), "Learn more",
            d("Tìm hiểu thêm"), d("了解更多"), o("詳しく見る")),
    ];
    MockFile {
        name: name.into(),
        dir: dir.into(),
        size_kb,
        status: FileStatus::Pending,
        updated: "Vừa nạp".into(),
        error: None,
        segments,
    }
}
