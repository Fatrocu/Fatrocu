use fatrocu_core::model::DocumentKind;
use std::{
    io::Write,
    path::Path,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
};

static TURKISH: AtomicBool = AtomicBool::new(true);

pub fn turkish() -> bool {
    TURKISH.load(Relaxed)
}

pub fn load(root: &Path) {
    TURKISH.store(
        std::fs::read(root.join("language")).as_deref().ok() != Some(b"en"),
        Relaxed,
    );
}

pub fn save(root: &Path, tr: bool) -> std::io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(root)?;
    file.write_all(if tr { b"tr" } else { b"en" })?;
    file.persist(root.join("language"))?;
    TURKISH.store(tr, Relaxed);
    Ok(())
}

pub fn kind(k: DocumentKind) -> &'static str {
    tr(match k {
        DocumentKind::Receipt => "Receipt",
        DocumentKind::ZReport => "Z report",
        DocumentKind::Utts => "UTTS / fuel slip",
        DocumentKind::EArchive => "Invoice",
    })
}

pub fn disclosure(endpoint: &fatrocu_core::inference::Endpoint) -> String {
    if turkish() {
        format!(
            "Belge içeriği {} adresindeki {} modeline gönderilecek. Yalnızca bu aktarıma izin veriyorsan devam et.",
            endpoint.url, endpoint.model
        )
    } else {
        endpoint.disclosure()
    }
}

const POPPLER_HELP: &str = "PDF rendering requires pdftoppm. Install Poppler, add the folder containing pdftoppm to PATH, then restart Fatrocu.";

// The pinned core adds this context directly above the OS spawn error.
// Keep all other failures intact, including missing input files and access errors.
pub fn document_error(error: &anyhow::Error) -> String {
    let mut chain = error.chain().peekable();
    while let Some(cause) = chain.next() {
        if chain
            .peek()
            .and_then(|e| e.downcast_ref::<std::io::Error>())
            .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
            && cause.to_string() == r#"Cannot start "pdftoppm". Check installation and PATH"#
        {
            return POPPLER_HELP.to_owned();
        }
    }
    format!("{error:#}")
}

pub fn tr(s: &str) -> &str {
    if !turkish() {
        return s;
    }
    match s {
        POPPLER_HELP => {
            "PDF sayfalarını görüntüye dönüştürmek için pdftoppm gerekiyor. Poppler’ı kurun, pdftoppm’nin bulunduğu klasörü PATH’e ekleyin ve Fatrocu’yu yeniden başlatın."
        }
        "Import documents" => "Belge ekle",
        "Taxpayer" => "Mükellef",
        "Select a profile" => "Mükellef seç",
        "Template" => "Şablon",
        "Select a template" => "Şablon seç",
        "Detect type per file · receipt, Z report or fuel slip" => "Belge türünü otomatik belirle",
        "Images and single-page PDFs only. Retry uncertain files with a manual type." => {
            "Görsel veya tek sayfalık PDF seç. Belirsiz belgelerde türü elle seçerek tekrar dene."
        }
        "Receipt" => "Fiş",
        "Z report" => "Z raporu",
        "UTTS / fuel slip" => "UTTS / Akaryakıt",
        "Merge tax rows with the same type and rate" => "Aynı tür ve orandaki vergileri birleştir",
        "Local OCR drafts" => "Yerel OCR",
        "Images and single-page PDFs use this device. Other formats use local parsers. Nothing is sent to a model endpoint." => {
            "Belgeler bu cihazda okunur. Modele veri gönderilmez."
        }
        "Manual / deterministic import without model inference" => "Model kullanmadan içe aktar",
        "Drop PDF, XML, HTML, JPG or PNG files here" => "Belgeleri buraya bırak",
        "Choose documents" => "Dosya seç",
        "Needs review" => "İncelenecek belgeler",
        "No documents waiting for review." => "İnceleme bekleyen belge yok.",
        "Review" => "İncele",
        "Source document" => "Belgenin aslı",
        "Previous page" => "Önceki sayfa",
        "Next page" => "Sonraki sayfa",
        "Loading preview…" => "Önizleme yükleniyor…",
        "Operation failed" => "İşlem başarısız oldu",
        "Preview unavailable." => "Önizleme kullanılamıyor.",
        "Retry preview" => "Önizlemeyi yeniden dene",
        "No source coordinates were extracted for the selected field." => {
            "Bu alanın belgedeki konumu belirlenemedi."
        }
        "Select a document from Upload or Approved." => {
            "Belgeler veya Onaylananlar sekmesinden bir belge seç."
        }
        "Detected type differs from the selected type. Check the original before approving." => {
            "Algılanan tür seçtiğin türden farklı. Onaylamadan önce aslına bak."
        }
        "Compare every suggestion with the original. Dates use YYYY-MM-DD." => {
            "Önerileri belgenin aslıyla karşılaştır. Tarih biçimi YYYY-AA-GG."
        }
        "Z number" => "Z numarası",
        "Verified" => "Doğruladım",
        "Taxes" => "Vergiler",
        "Merge same-type, same-rate rows in export" => {
            "Dışa aktarırken aynı tür ve oranı birleştir"
        }
        "Edit original source rows below; changing the merge view never discards them." => {
            "Birleştirme asıl satırları değiştirmez."
        }
        "Remove row" => "Satırı kaldır",
        "Tax type" => "Vergi türü",
        "Rate" => "Oran",
        "Base" => "Matrah",
        "Amount" => "Tutar",
        "Add tax row" => "Vergi satırı ekle",
        "Save corrections" => "Düzeltmeleri kaydet",
        "Save and approve this document" => "Kaydet ve onayla",
        "Approved" => "Onaylananlar",
        "Send back to review" => "İncelemeye geri gönder",
        "Delete this document" => "Belgeyi sil",
        "Approved documents" => "Onaylanan belgeler",
        "Select all" => "Tümünü seç",
        "Clear selection" => "Seçimi kaldır",
        "View" => "Görüntüle",
        "Back to review" => "İncelemeye al",
        "Delete" => "Sil",
        "Export Excel" => "Excel'e aktar",
        "Export CSV" => "CSV'ye aktar",
        "Export JSON" => "JSON'a aktar",
        "Settings / About" => "Ayarlar",
        "Provider protocol" => "Sağlayıcı protokolü",
        "OpenAI compatible" => "OpenAI uyumlu",
        "Fatrocu 3.1 · local document workspace" => "Fatrocu 3.1 · Yerel belge yönetimi",
        "Taxpayer profiles" => "Mükellefler",
        "Legal name" => "Ad veya ticari unvan",
        "Create taxpayer" => "Mükellef oluştur",
        "Select" => "Seç",
        "Rename using name above" => "Yukarıdaki adı kullan",
        "Delete unused profile" => "Kullanılmayan profili sil",
        "For local models, start your provider separately. Save its URL and model ID before testing." => {
            "Yerel model için sağlayıcıyı ayrı başlat. Kayıtlı bağlantıyı sınamadan önce adresi ve model kimliğini kaydet."
        }
        "Model API endpoint (HTTP/OpenAI compatible)" => "Model API adresi",
        "Model ID" => "Model kimliği",
        "Credential environment variable name (leave blank for local use)" => {
            "API anahtarını içeren ortam değişkeni (yerel kullanımda boş bırak)"
        }
        "Default export" => "Varsayılan çıktı biçimi",
        "Enable local telemetry preference" => "Yerel kullanım ölçümünü etkinleştir",
        "Telemetry package collection is pending the contents/deletion policy decision. No package is collected, uploaded or deleted." => {
            "Henüz kullanım verisi toplanmıyor, yüklenmiyor veya silinmiyor."
        }
        "Save settings" => "Ayarları kaydet",
        "Check saved endpoint" => "Kayıtlı bağlantıyı sına",
        "Back up local data" => "Yerel verileri yedekle",
        "Custom template editor" => "Şablon düzenleyici",
        "Start from a built-in family and add named scalar fields." => {
            "Hazır şablon seç ve yeni alanları adlandır."
        }
        "Custom template" => "Özel şablon",
        "Template ID" => "Şablon kimliği",
        "Template name" => "Şablon adı",
        "New field key / label" => "Alan anahtarı / etiketi",
        "Add field" => "Alan ekle",
        "Save custom template" => "Şablonu kaydet",
        "Check for updates" => "Güncellemeleri denetle",
        "Update" => "Güncelle",
        "Update available in Settings" => "Yeni sürüm var",
        "External document transfer" => "Harici belge aktarımı",
        "Send these documents" => "Bu belgeleri gönder",
        "Cancel" => "Vazgeç",
        "Unsaved corrections" => "Kaydedilmemiş düzeltmeler",
        "Save your corrections before switching, or discard the unsaved changes." => {
            "Geçiş yapmadan önce düzeltmeleri kaydet veya değişikliklerden vazgeç."
        }
        "Keep editing" => "Düzenlemeye dön",
        "Discard changes and open document" => "Değişiklikleri sil ve belgeyi aç",
        "Delete document permanently?" => "Belge kalıcı olarak silinsin mi?",
        "This deletes the retained original and work record from this device." => {
            "Belgenin saklanan aslı ve çalışma kaydı cihazdan silinecek."
        }
        "Delete original and record" => "Belgeyi ve kaydı sil",
        "Second read failed. Check the local OCR installation. Only Tesseract results are available." => {
            "İkinci okuma başarısız. Yalnızca Tesseract sonuçları var. OCR kurulumunu kontrol et."
        }
        "Tesseract only · RapidOCR is not configured." => {
            "Yalnızca Tesseract · RapidOCR yapılandırılmadı."
        }
        "No regions selected for a second read." => "İkinci okumaya gerek kalmadı.",
        "Reading locally…" => "Cihazda okunuyor…",
        "Close text" => "Metni kapat",
        "PDF text layer" => "PDF metin katmanı",
        "Turkish OCR · straightened" => "Türkçe OCR · Eğim düzeltildi",
        "Turkish OCR" => "Türkçe OCR",
        "Previous" => "Geri",
        "Next" => "İleri",
        "Check against the original. Nothing here is saved or approved." => {
            "Aslıyla karşılaştır. Bu önizleme kaydedilmez ve onaylanmaz."
        }
        "Document no." => "Belge no.",
        "Date" => "Tarih",
        "Total" => "Toplam",
        "VAT" => "KDV",
        "No text detected." => "Metin bulunamadı.",
        "Inbox" => "Gelen kutusu",
        "Watch local folder" => "Klasör izle",
        "Stop watching" => "İzlemeyi durdur",
        "Selecting or scanning folder…" => "Klasör seçiliyor veya taranıyor…",
        "Seen means scanned before, not posted. Similarity is only a hint. Choose the correct template above before import." => {
            "Taranmış belgeler henüz kayda alınmamış olabilir. Benzerlik önerilerini ve şablonu kontrol et."
        }
        "Import" => "İçe aktar",
        "Image quality only. Scores below 85 suggest manual inspection." => {
            "Görsel kalitesi 85'in altındaysa elle kontrol et."
        }
        "Read text" => "Metni oku",
        "Seen" => "Tarandı",
        "Exact copy" => "Birebir kopya",
        "Possibly similar" => "Benzer olabilir",
        "Recognition score for the original suggestion. It does not verify the field or any edits." => {
            "İlk önerinin okuma puanı. Alanı veya değişiklikleri doğrulamaz."
        }
        "Unscored" => "Puansız",
        "Resume" => "Devam et",
        "Pause after file" => "Bu dosyadan sonra duraklat",
        "Pause" => "Duraklat",
        "Cancel pending" => "Bekleyenleri iptal et",
        "Dismiss" => "Kapat",
        "Import errors" => "Aktarım hataları",
        "Ready" => "Hazır",
        "Saved" => "Kaydedildi",
        "Source loaded" => "Belge açıldı",
        "Export cancelled" => "Dışa aktarma iptal edildi",
        "Backup cancelled" => "Yedekleme iptal edildi",
        "Working..." => "İşleniyor…",
        "Loading local workspace..." => "Yerel veriler yükleniyor…",
        "Create and select a taxpayer profile before importing documents." => {
            "Önce mükellef oluştur ve seç."
        }
        "Select a taxpayer first." => "Önce mükellef seç.",
        "Select a template first." => "Önce şablon seç.",
        "Wait for the current operation before dropping files." => {
            "Dosya eklemek için işlem bitene kadar bekle."
        }
        "Background worker stopped. Restart the application." => {
            "Arka plan işlemi durdu. Uygulamayı yeniden başlat."
        }
        "Model connection is healthy" => "Model bağlantısı çalışıyor",
        "You are using the latest stable release" => "En son kararlı sürümü kullanıyorsun",
        "Document number" => "Belge numarası",
        "Gross total" => "Genel toplam",
        "Currency" => "Para birimi",
        "Seller VKN/TCKN" => "Satıcı VKN/TCKN",
        "Buyer VKN/TCKN" => "Alıcı VKN/TCKN",
        "Seller legal name" => "Satıcı unvanı",
        "Buyer legal name" => "Alıcı unvanı",
        "Vehicle plate (UTTS only)" => "Plaka (yalnızca UTTS)",
        "Purchase / sale" => "Alış / satış",
        "OKC / Z report / UTTS" => "ÖKC / Z raporu / UTTS",
        "e-Archive" => "e-Arşiv",
        "Value requires human review" => "Kullanıcı kontrolü gerekiyor",
        "Missing or unreadable; correct or explicitly acknowledge" => {
            "Eksik veya okunamıyor. Düzelt ya da eksikliği onayla."
        }
        "Conflicting OCR readings. Check the original and enter the correct value." => {
            "Okumalar uyuşmuyor. Belgedeki doğru değeri gir."
        }
        "No tax rows extracted; confirm the source has no readable tax table" => {
            "Okunabilir vergi tablosu olmadığını doğrula."
        }
        "Missing or unreviewed tax field" => "Eksik veya kontrol edilmemiş vergi alanı",
        "Invalid decimal" => "Geçersiz ondalık sayı",
        "Invalid source coordinates" => "Geçersiz belge konumu",
        "Tax ID must contain 10 or 11 digits" => "Vergi kimliği 10 veya 11 rakam olmalı",
        "Use a valid YYYY-MM-DD date" => "YYYY-AA-GG biçiminde geçerli bir tarih gir",
        "Invalid gross total" => "Geçersiz toplam",
        "Use purchase or sale" => "purchase veya sale gir",
        "document_number" => "Belge numarası",
        "gross_total" => "Genel toplam",
        "date" => "Tarih",
        "taxes" => "Vergiler",
        "currency" => "Para birimi",
        "buyer_tax_id" => "Alıcı VKN/TCKN",
        "seller_tax_id" => "Satıcı VKN/TCKN",
        "seller_name" => "Satıcı unvanı",
        "buyer_name" => "Alıcı unvanı",
        "direction" => "Alış / satış",
        "vehicle_plate" => "Plaka",
        "tax_total" => "KDV toplamı",
        "Check page boundaries and lighting" => "Kadrajı ve ışığı kontrol et",
        "Check for a cropped page" => "Sayfa kesilmiş olabilir",
        "Move closer" => "Yaklaş",
        "Check text and glare" => "Yazıyı ve yansımayı kontrol et",
        "Hold still for focus" => "Netlik için sabit tut",
        "Add more light" => "Işığı artır",
        "Check text" => "Metni kontrol et",
        "Uneven lighting" => "Dengesiz ışık",
        "Clear" => "Net",
        "Documents" => "Belgeler",
        "Reconciliation" => "Mutabakat",
        "Settings" => "Ayarlar",
        "Reading options" => "Okuma ayarları",
        "New taxpayer" => "Yeni mükellef",
        "Choose a taxpayer to compare saved documents." => {
            "Kayıtlı belgeleri karşılaştırmak için mükellef seç."
        }
        "Saved drafts and approved documents only. No external ledger is connected." => {
            "Yalnızca kayıtlı taslaklar ve onaylı belgeler karşılaştırılır. Harici muhasebe kaydı bağlı değil."
        }
        "Amount mismatch" => "Tutar farkı",
        "Different taxpayer" => "Farklı mükellef",
        "Possible duplicate" => "Olası mükerrer",
        "No discrepancies detected in the available fields." => {
            "Mevcut alanlarda uyuşmazlık bulunmadı."
        }
        "No saved documents yet." => "Henüz kayıtlı belge yok.",
        "Detected type" => "Algılanan tür",
        "Draft" => "Taslak",
        "Approved record" => "Onaylı",
        "Language preference could not be saved." => "Dil tercihi kaydedilemedi.",
        "Review queue" => "İnceleme",
        "All pending documents" => "İnceleme listesi",
        "Model enabled" => "Model etkin",
        "purchase" => "Alış",
        "sale" => "Satış",
        "File" => "Dosya",
        "Type" => "Tür",
        "Checks" => "Kontrol",
        "Legal name is required" => "Ad veya ticari unvan gerekli",
        "Choose a parent folder for a new backup" => "Yedekleme klasörünü seç",
        "Cannot safely detect the OKC type. Select the document type manually and retry." => {
            "ÖKC türü belirlenemedi. Belge türünü elle seçip yeniden dene."
        }
        "This exact file was already imported for this taxpayer. Check Review and Approved." => {
            "Bu dosya aynı mükellefe daha önce eklendi. İnceleme ve Onaylananlar sekmelerini kontrol et."
        }
        "Automatic type detection requires an image or single-page PDF" => {
            "Otomatik tür seçimi için görsel veya tek sayfalık PDF gerekli."
        }
        "Local OCR drafts require a single page. Split the PDF or review each page separately." => {
            "Yerel OCR için tek sayfa gerekli. PDF dosyasını böl veya sayfaları ayrı incele."
        }
        "Local OCR needs Tesseract with Turkish language data (tur)" => {
            "Yerel OCR için Türkçe dil paketli Tesseract gerekli."
        }
        "Device serial" => "Cihaz sicili",
        "Confirm the device serial on the source before checking the sequence." => {
            "Sıra kontrolünden önce cihaz sicilini belgeden doğrula."
        }
        "Month" => "Dönem",
        "Open ledger CSV" => "Muhasebe CSV seç",
        "Disconnect" => "Bağlantıyı kaldır",
        "Column mapping" => "Sütun eşlemesi",
        "Local records only. Drop a UTF-8 ledger CSV to compare." => {
            "Yerel belgeler gösteriliyor. Karşılaştırmak için UTF-8 muhasebe CSV dosyasını buraya bırak."
        }
        "Saved records only. Check undated documents separately. Z gaps are estimates between readings on the same device." => {
            "Kaydedilen belgeler kullanılır. Tarihsiz belgeleri ayrıca kontrol et. Z boşlukları aynı cihazın iki raporu arasındaki olası eksiklerdir."
        }
        "Findings" => "Bulgu",
        "Matched" => "Eşleşen",
        "Draft message" => "Mesaj hazırla",
        "Copy draft" => "Taslağı kopyala",
        "Discard draft" => "Taslağı sil",
        "Editable draft only. Verify before sharing." => {
            "Bu taslak gönderilmez. Paylaşmadan önce kontrol et."
        }
        "Document not found" => "Belge bulunamadı",
        "Not in ledger" => "Muhasebe kaydı yok",
        "Currency mismatch" => "Para birimi farklı",
        "Multiple candidates" => "Birden fazla aday",
        "Check missing fields" => "Eksik alanları kontrol et",
        "File and record disagree" => "Dosya ve kayıt uyuşmuyor",
        "Possible Z gap" => "Olası Z raporu boşluğu",
        "Check counter reset" => "Sayaç sıfırlanmış olabilir",
        "Show more" => "Daha fazla göster",
        "Use YYYY-MM" => "Dönemi YYYY-AA biçiminde gir.",
        "No ledger rows for this month" => "Seçilen ay için CSV kaydı yok.",
        "Wrong ledger profile" => "Mükellef değişti. Dosyayı tekrar seç.",
        "Records changed. Recheck this draft." => "Kayıtlar değişti. Taslağı tekrar kontrol et.",
        "Assistant" => "Asistan",
        "Drafts" => "Taslaklar",
        "Z findings" => "Z bulguları",
        "Check Z reports and unreadable receipts" => {
            "Z raporlarını ve okunamayan fişleri kontrol et"
        }
        "Unreadable receipts" => "Okunamayan fişler",
        "Duplicates" => "Mükerrerler",
        "Ledger" => "Muhasebe",
        "Z reports" => "Z raporları",
        "Approved preview" => "Onaylı belge önizlemesi",
        "List documents" => "Belgeleri listele",
        "Find duplicates" => "Mükerrerleri bul",
        "Check ledger" => "Muhasebe kayıtlarını kontrol et",
        "Prepare import preview" => "Aktarım önizlemesi hazırla",
        "Include drafts" => "Mesaj taslakları hazırla",
        "Allow preview" => "Önizlemeye izin ver",
        "Use model planner" => "Modelle planla",
        "Only task text and allowed tools are shared. Keep personal data out." => {
            "Yalnızca görev metni ve izinli araçlar paylaşılır. Kişisel bilgi yazma."
        }
        "Allow remote planning once" => "Bu görev için uzaktaki modele izin ver",
        "Run checks" => "Kontrol et",
        "Task stopped" => "Görev durdu",
        "Document" => "Belge",
        "Unclear reading" => "Okuma belirsiz",
        "Missing number or total" => "Numara veya toplam eksik",
        "Check task period" => "Görevdeki dönemle seçili dönem uyuşmuyor.",
        "Unsupported task" => "Desteklenen görevlerden birini seç.",
        "Attach a ledger for this taxpayer" => {
            "Mutabakat bölümünde bu mükellefe ait bir CSV aç ve burada seç."
        }
        "Tool permission denied" => "İstenen işlem için izin gerekli.",
        "Choose checks for the draft" => "Mesaj için Z raporu, fiş veya muhasebe kontrolü seç.",
        "Invalid tool plan" => "Model geçersiz bir plan verdi.",
        "Repeated tool" => "Model aynı aracı tekrar seçti.",
        "Model request failed" => "Modele erişilemedi.",
        "Model rejected the request" => "Model isteği reddetti.",
        "Enter a short task" => "Daha kısa bir görev yaz.",
        "Interrupted import" => "Yarım kalan aktarım",
        "Discard pending" => "Bekleyenleri iptal et",
        "Pending files" => "Bekleyen dosyalar",
        "Another window is importing documents" => "Başka bir pencerede aktarım sürüyor",
        "Source unavailable or changed" => "Kaynak dosyaya erişilemiyor veya dosya değişti",
        "Invalid import journal" => "Aktarım kuyruğu okunamadı",
        "Taxpayer or template changed. Discard and import again." => {
            "Mükellef veya şablon değişti. Bekleyenleri iptal edip yeniden aktar."
        }
        "No findings for these checks." => "Seçilen kontrollerde bulgu yok.",
        "No saved documents for this month." => "Bu ay için kayıtlı belge yok.",
        "Auto" => "Otomatik",
        "Invoice" => "Fatura",
        "Continue with ChatGPT" => "ChatGPT ile devam et",
        "Other account" => "Başka hesap",
        "Sign out" => "Çıkış yap",
        "Finish in your browser" => "Tarayıcıda girişi tamamla",
        "Manage usage" => "Kullanımı yönet",
        "Eligible requests use your ChatGPT plan. Manage usage in ChatGPT settings." => {
            "Uygun istekler ChatGPT planından düşer. Kullanımı ChatGPT ayarlarından yönetebilirsin."
        }
        "Continue" => "Devam et",
        "Local parsing · UBL XML, invoice PDFs and receipt images. Check scanned pages before approval." => {
            "UBL XML, PDF fatura ve fiş fotoğrafları cihazda okunur. Onaylamadan önce taranan sayfaları kontrol et."
        }
        "Offline" => "Çevrimdışı",
        "You" => "Sen",
        "ChatGPT chat" => "ChatGPT sohbeti",
        "ChatGPT checks" => "ChatGPT ile kontrol",
        "Model planner" => "Modelle planla",
        "Write a message" => "Mesaj yaz",
        "Allow this request once" => "Bu istek için izin ver",
        "Include the last chat question and answer" => "Son sohbet sorusunu ve yanıtını da gönder",
        "Select a regular folder" => "Normal bir klasör seç.",
        "Select a separate document folder" => "Çalışma alanının dışında bir belge klasörü seç.",
        "Invalid backup folder" => "Yedek klasörü geçersiz.",
        "No supported documents" => "Desteklenen belge bulunamadı.",
        "Links and special files are blocked" => "Bağlantılara ve özel dosyalara izin verilmiyor.",
        "Conversation too large" => "Mesaj geçmişe kaydedilemeyecek kadar uzun.",
        "Send" => "Gönder",
        "Back up and inspect folder" => "Klasörü yedekle ve incele",
        "Clear history" => "Geçmişi temizle",
        "This folder only. Verify a local SQLite or ZIP backup before listing documents." => {
            "Yalnız bu klasördeki belgeler listelenir. Önce yerel SQLite veya ZIP yedeği doğrulanır."
        }
        "Allow once" => "Bir kez izin ver",
        "Skills" => "Beceriler",
        "Save a local check as a shortcut. Permissions are requested each time." => {
            "Yerel bir kontrolü kısayol olarak kaydet. Her çalıştırmada izinler yeniden sorulur."
        }
        "Skill name" => "Beceri adı",
        "Save check" => "Kontrolü kaydet",
        "Remove" => "Kaldır",
        "Invalid skill" => "Beceri adını ve görevini kontrol et.",
        "Sign-in stopped" => "Giriş durduruldu",
        "ChatGPT usage limit reached" => "ChatGPT kullanım sınırına ulaşıldı",
        "Sign in again or check plan access" => "Yeniden giriş yap veya plan erişimini kontrol et",
        "OpenAI request declined" => "OpenAI isteği reddetti",
        "Incomplete response" => "Yanıt tamamlanamadı",
        _ => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_missing_pdf_renderer_gets_installation_help() {
        use std::io::{Error, ErrorKind};
        let spawn = |tool: &str, kind| {
            anyhow::Error::new(Error::from(kind)).context(format!(
                "Cannot start {tool:?}. Check installation and PATH"
            ))
        };
        let missing = spawn("pdftoppm", ErrorKind::NotFound);
        assert_eq!(document_error(&missing), POPPLER_HELP);
        assert_eq!(
            document_error(&missing.context("PDF preview")),
            POPPLER_HELP
        );
        for other in [
            spawn("pdftotext", ErrorKind::NotFound),
            spawn("pdftoppm", ErrorKind::PermissionDenied),
            anyhow::Error::new(Error::from(ErrorKind::NotFound)).context("Open source PDF"),
            anyhow::anyhow!("Document helper timed out"),
        ] {
            assert_eq!(document_error(&other), format!("{other:#}"));
        }
    }

    #[test]
    fn language_survives_restart_and_can_be_changed() {
        let dir = tempfile::tempdir().unwrap();
        load(dir.path());
        assert_eq!(tr("Documents"), "Belgeler");
        assert!(tr(POPPLER_HELP).contains("yeniden başlatın"));
        save(dir.path(), false).unwrap();
        TURKISH.store(true, Relaxed);
        load(dir.path());
        assert_eq!(tr("Documents"), "Documents");
        assert_eq!(tr(POPPLER_HELP), POPPLER_HELP);
        save(dir.path(), true).unwrap();
        assert_eq!(kind(DocumentKind::ZReport), "Z raporu");
    }
}
