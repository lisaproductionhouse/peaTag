//! Dữ liệu giả lập cho giai đoạn dựng giao diện (chưa đọc HTML thật, chưa gọi API).

use gpui::SharedString;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Vi,
    En,
    Cn,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::Vi, Lang::En, Lang::Cn];

    fn index(self) -> usize {
        match self {
            Lang::Vi => 0,
            Lang::En => 1,
            Lang::Cn => 2,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Vi => "VI",
            Lang::En => "EN",
            Lang::Cn => "CN",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Lang::Vi => "Tiếng Việt",
            Lang::En => "English",
            Lang::Cn => "中文",
        }
    }

    pub fn html_lang(self) -> &'static str {
        match self {
            Lang::Vi => "vi",
            Lang::En => "en",
            Lang::Cn => "zh-CN",
        }
    }

    pub fn url_prefix(self) -> &'static str {
        match self {
            Lang::Vi => "",
            Lang::En => "en/",
            Lang::Cn => "zh/",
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

/// Trạng thái của một đoạn nội dung khi so bản mới với bản đã xuất (chế độ Cập nhật).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Same,
    Added,
    Modified,
    Removed,
}

/// Một đoạn văn bản nằm trong một thẻ HTML, kèm bản dịch VI / EN / CN.
#[derive(Clone)]
pub struct Segment {
    pub tag: SharedString,
    pub key: SharedString,
    text: [SharedString; 3],
    prev: Option<[SharedString; 3]>,
    pub change: Change,
}

impl Segment {
    pub fn text(&self, lang: Lang) -> SharedString {
        self.text[lang.index()].clone()
    }

    /// Nội dung ở bản đã xuất trước đó (khác bản hiện tại nếu đoạn bị sửa).
    pub fn prev_text(&self, lang: Lang) -> SharedString {
        match &self.prev {
            Some(prev) => prev[lang.index()].clone(),
            None => self.text(lang),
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

    fn modified(
        mut self,
        vi: impl Into<SharedString>,
        en: impl Into<SharedString>,
        cn: impl Into<SharedString>,
    ) -> Self {
        self.change = Change::Modified;
        self.prev = Some([vi.into(), en.into(), cn.into()]);
        self
    }
}

fn seg(
    tag: &'static str,
    key: impl Into<SharedString>,
    vi: impl Into<SharedString>,
    en: impl Into<SharedString>,
    cn: impl Into<SharedString>,
) -> Segment {
    Segment {
        tag: tag.into(),
        key: key.into(),
        text: [vi.into(), en.into(), cn.into()],
        prev: None,
        change: Change::Same,
    }
}

#[derive(Clone)]
pub struct MockFile {
    pub name: SharedString,
    pub dir: SharedString,
    pub size_kb: f32,
    pub tags: usize,
    pub strings: usize,
    pub status: FileStatus,
    pub updated: SharedString,
    pub error: Option<SharedString>,
    pub segments: Vec<Segment>,
}

impl MockFile {
    #[allow(clippy::too_many_arguments)]
    fn new(
        name: &'static str,
        dir: &'static str,
        size_kb: f32,
        tags: usize,
        strings: usize,
        status: FileStatus,
        updated: &'static str,
        segments: Vec<Segment>,
    ) -> Self {
        Self {
            name: name.into(),
            dir: dir.into(),
            size_kb,
            tags,
            strings,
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
        MockFile::new("index.html", "", 18.6, 412, 64, FileStatus::Done, "2 giờ trước", vec![
            seg("title", "home.title", "Pea Studio – Trang chủ", "Pea Studio – Home", "Pea Studio – 首页"),
            seg("h1", "home.hero.title", "Xuất bản nội dung đa ngôn ngữ trong vài phút", "Publish multilingual content in minutes", "几分钟内发布多语言内容")
                .modified("Xuất bản nội dung đa ngôn ngữ thật dễ dàng", "Publish multilingual content with ease", "轻松发布多语言内容"),
            seg("p", "home.hero.desc", "peaTag tự gắn thẻ, tách chuỗi và đồng bộ bản dịch cho toàn bộ website của bạn.", "peaTag tags your pages, extracts strings and keeps translations in sync across your whole site.", "peaTag 自动为整个网站添加标签、提取字符串并同步翻译。"),
            seg("button", "home.hero.cta", "Dùng thử miễn phí", "Try it free", "免费试用"),
            seg("a", "home.hero.demo", "Xem video giới thiệu", "Watch the intro video", "观看介绍视频").added(),
            seg("h2", "home.features.title", "Vì sao chọn peaTag?", "Why peaTag?", "为什么选择 peaTag？"),
            seg("li", "home.features.fast", "Xử lý hàng trăm trang trong một lần chạy", "Process hundreds of pages in a single run", "一次运行即可处理数百个页面"),
            seg("li", "home.features.safe", "Giữ nguyên cấu trúc và định dạng HTML gốc", "Keeps your original HTML structure and formatting", "保留原始 HTML 结构和格式"),
            seg("li", "home.features.compare", "Đối chiếu song song bản cũ và bản mới", "Compare old and new versions side by side", "并排对比新旧版本").added(),
            seg("p", "home.promo", "Ưu đãi mùa hè: giảm 30% gói năm", "Summer offer: 30% off annual plans", "夏季优惠：年度套餐七折").removed(),
        ]),
        MockFile::new("gioi-thieu.html", "pages", 9.4, 186, 21, FileStatus::Pending, "35 phút trước", vec![
            seg("title", "about.title", "Giới thiệu – Pea Studio", "About – Pea Studio", "关于我们 – Pea Studio"),
            seg("h1", "about.heading", "Chúng tôi là Pea Studio", "We are Pea Studio", "我们是 Pea Studio"),
            seg("p", "about.mission", "Sứ mệnh của chúng tôi là giúp doanh nghiệp Việt tiếp cận khách hàng toàn cầu bằng chính ngôn ngữ của họ.", "Our mission is to help Vietnamese businesses reach customers worldwide in their own language.", "我们的使命是帮助越南企业用客户自己的语言触达全球客户。")
                .modified("Sứ mệnh của chúng tôi là đưa sản phẩm Việt ra thế giới.", "Our mission is to bring Vietnamese products to the world.", "我们的使命是让越南产品走向世界。"),
            seg("h2", "about.team", "Đội ngũ", "Our team", "我们的团队"),
            seg("p", "about.team.desc", "12 kỹ sư và biên dịch viên làm việc tại Hà Nội và TP. Hồ Chí Minh.", "12 engineers and translators based in Hanoi and Ho Chi Minh City.", "12 名工程师和译员，分布在河内和胡志明市。"),
            seg("a", "about.careers", "Xem vị trí đang tuyển", "See open positions", "查看在招职位").added(),
        ]),
        MockFile::new("san-pham.html", "pages", 14.2, 268, 33, FileStatus::Pending, "1 giờ trước", vec![
            seg("title", "products.title", "Sản phẩm – Pea Studio", "Products – Pea Studio", "产品 – Pea Studio"),
            seg("h1", "products.heading", "Bộ công cụ cho đội nội dung", "A toolkit for content teams", "为内容团队打造的工具套件"),
            seg("h3", "products.desktop", "peaTag Desktop", "peaTag Desktop", "peaTag 桌面版"),
            seg("p", "products.desktop.desc", "Gắn thẻ và xuất HTML đa ngôn ngữ ngay trên máy tính của bạn.", "Tag and export multilingual HTML right on your computer.", "在您的电脑上直接为 HTML 添加标签并导出多语言版本。"),
            seg("h3", "products.cloud", "peaTag Cloud", "peaTag Cloud", "peaTag 云端版"),
            seg("p", "products.cloud.desc", "Cả nhóm cùng cập nhật bản dịch theo thời gian thực.", "Your whole team updates translations in real time.", "团队实时协作更新翻译。")
                .modified("Lưu trữ bản dịch trên đám mây.", "Store translations in the cloud.", "在云端存储翻译。"),
            seg("button", "products.cta", "So sánh các gói", "Compare plans", "比较套餐"),
        ]),
        MockFile::new("bang-gia.html", "pages", 7.8, 154, 18, FileStatus::Done, "Hôm qua", vec![
            seg("title", "pricing.title", "Bảng giá – Pea Studio", "Pricing – Pea Studio", "价格 – Pea Studio"),
            seg("h1", "pricing.heading", "Bảng giá đơn giản, minh bạch", "Simple, transparent pricing", "简单透明的价格"),
            seg("h3", "pricing.free", "Miễn phí", "Free", "免费版"),
            seg("p", "pricing.free.desc", "Tối đa 20 trang, 2 ngôn ngữ.", "Up to 20 pages, 2 languages.", "最多 20 个页面，2 种语言。"),
            seg("h3", "pricing.pro", "Chuyên nghiệp", "Pro", "专业版"),
            seg("p", "pricing.pro.desc", "Không giới hạn trang, 3 ngôn ngữ, hỗ trợ ưu tiên.", "Unlimited pages, 3 languages, priority support.", "页面不限，3 种语言，优先支持。")
                .modified("Không giới hạn trang và ngôn ngữ.", "Unlimited pages and languages.", "页面和语言均不限。"),
            seg("button", "pricing.cta", "Nâng cấp ngay", "Upgrade now", "立即升级"),
        ]),
        MockFile::new("lien-he.html", "pages", 6.1, 132, 14, FileStatus::Error, "3 giờ trước", vec![
            seg("title", "contact.title", "Liên hệ – Pea Studio", "Contact – Pea Studio", "联系我们 – Pea Studio"),
            seg("h1", "contact.heading", "Liên hệ với chúng tôi", "Get in touch", "联系我们"),
            seg("p", "contact.desc", "Đội hỗ trợ phản hồi trong vòng 24 giờ làm việc.", "Our support team replies within 24 business hours.", "支持团队将在 24 个工作小时内回复。"),
            seg("label", "contact.email", "Email của bạn", "Your email", "您的邮箱"),
            seg("label", "contact.message", "Nội dung tin nhắn", "Your message", "留言内容"),
            seg("button", "contact.send", "Gửi tin nhắn", "Send message", "发送消息"),
        ])
        .with_error("Thẻ <form> ở dòng 42 chưa được đóng. Đóng thẻ rồi nạp lại tệp để peaTag phân tích đầy đủ."),
        MockFile::new("ra-mat-peatag.html", "blog", 11.3, 205, 27, FileStatus::Pending, "10 phút trước", vec![
            seg("title", "blog.launch.title", "Ra mắt peaTag 1.0 – Blog", "Introducing peaTag 1.0 – Blog", "peaTag 1.0 正式发布 – 博客"),
            seg("h1", "blog.launch.heading", "peaTag 1.0 chính thức ra mắt", "peaTag 1.0 is here", "peaTag 1.0 正式发布"),
            seg("small", "blog.launch.meta", "Đăng ngày 02/12/2026, đọc trong 4 phút", "Posted on Dec 2, 2026, 4 min read", "发布于 2026年12月2日，阅读约 4 分钟"),
            seg("p", "blog.launch.intro", "Sau 8 tháng thử nghiệm cùng 40 doanh nghiệp, chúng tôi phát hành phiên bản 1.0.", "After 8 months of testing with 40 businesses, we're releasing version 1.0.", "经过与 40 家企业 8 个月的测试，我们发布了 1.0 版本。"),
            seg("h2", "blog.launch.new", "Có gì mới?", "What's new?", "有哪些新功能？"),
            seg("li", "blog.launch.new.update", "Chế độ Cập nhật chỉ xử lý phần thay đổi", "Update mode only processes what changed", "更新模式仅处理变更内容").added(),
            seg("li", "blog.launch.new.cn", "Hỗ trợ tiếng Trung giản thể", "Simplified Chinese support", "支持简体中文"),
        ]),
        MockFile::new("hoi-dap.html", "pages", 8.9, 171, 24, FileStatus::Pending, "5 phút trước", vec![
            seg("title", "faq.title", "Hỏi đáp – Pea Studio", "FAQ – Pea Studio", "常见问题 – Pea Studio"),
            seg("h1", "faq.heading", "Câu hỏi thường gặp", "Frequently asked questions", "常见问题"),
            seg("h3", "faq.q1", "peaTag có thay đổi mã HTML của tôi không?", "Does peaTag change my HTML?", "peaTag 会修改我的 HTML 吗？"),
            seg("p", "faq.a1", "Không. peaTag chỉ thêm thuộc tính data-pt, cấu trúc gốc được giữ nguyên.", "No. peaTag only adds data-pt attributes; the original structure stays intact.", "不会。peaTag 只添加 data-pt 属性，原始结构保持不变。"),
            seg("h3", "faq.q2", "Tôi có thể xuất những ngôn ngữ nào?", "Which languages can I export?", "可以导出哪些语言？"),
            seg("p", "faq.a2", "Hiện hỗ trợ tiếng Việt, tiếng Anh và tiếng Trung.", "Vietnamese, English and Chinese are supported.", "目前支持越南语、英语和中文。")
                .modified("Hiện hỗ trợ tiếng Việt và tiếng Anh.", "Vietnamese and English are supported.", "目前支持越南语和英语。"),
        ]),
    ]
}

const EXTRA_NAMES: [&str; 5] = [
    "tuyen-dung.html",
    "doi-tac.html",
    "su-kien.html",
    "chinh-sach.html",
    "dieu-khoan.html",
];

/// Tệp mẫu được thêm khi bấm vào vùng nạp tệp (giả lập hộp thoại chọn tệp).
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
    let stem = name
        .trim_end_matches(".html")
        .trim_end_matches(".htm")
        .to_string();
    let segments = vec![
        seg("title", format!("{stem}.title"), format!("{stem} – Pea Studio"), format!("{stem} – Pea Studio"), format!("{stem} – Pea Studio")),
        seg("h1", format!("{stem}.heading"), format!("Nội dung trang “{stem}”"), format!("Content of “{stem}”"), format!("“{stem}” 页面内容")),
        seg("p", format!("{stem}.note"), "Đây là nội dung giả lập. peaTag sẽ đọc tệp thật ở bước tiếp theo.", "This is mock content. peaTag will read the real file in a later step.", "这是模拟内容。peaTag 将在后续步骤中读取真实文件。").added(),
        seg("button", format!("{stem}.cta"), "Tìm hiểu thêm", "Learn more", "了解更多"),
    ];
    MockFile {
        tags: 40 + stem.len() * 3,
        name: name.into(),
        dir: dir.into(),
        size_kb,
        strings: 4,
        status: FileStatus::Pending,
        updated: "Vừa nạp".into(),
        error: None,
        segments,
    }
}
