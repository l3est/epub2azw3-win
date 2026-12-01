# epub2azw3-win

A lightweight Windows app written in Rust for converting `.epub` eBooks to Kindle's `.azw3` format, built specifically to handle Persian (RTL) and English (LTR) books properly without needing Calibre or `kindlegen`.

## What it does

- **Standalone `.exe`:** Converts EPUB to AZW3 completely offline with zero external dependencies.
- **Persian & English support:** Automatically detects the book's language and sets proper right-to-left layout and page direction for Kindle.
- **Persian text cleanup:** Optionally normalizes Arabic Yeh/Kaf (`ي` / `ك`) to standard Persian (`ی` / `ک`).
- **Font embedding:** Lets you bundle a custom `.ttf` or `.otf` font (like [Vazirmatn](https://github.com/rastikerdar/vazirmatn)) directly into the book so Persian letters render cleanly on Kindle.
- **GUI & CLI:** Drag and drop files into the window, or run it from PowerShell/CMD.

## Build & Run

Requires [Rust 1.85+](https://rustup.rs) on Windows.

```powershell
cargo build --release
```

Run the app by double-clicking `target\release\epub2azw3-win.exe`, or use it from the terminal:

```powershell
.\target\release\epub2azw3-win.exe book.epub
.\target\release\epub2azw3-win.exe ketab.epub ketab.azw3 --persian --font Vazirmatn-Regular.ttf
```

> **Kindle tip:** If you embed a custom font, open the `Aa` menu on your Kindle and choose **Publisher Font** to use it.

## License

Licensed under the [MIT License](LICENSE).

---

<div dir="rtl">

## مبدل EPUB به AZW3 برای ویندوز

یک ابزار سبک و بدون پیش‌نیاز برای ویندوز (نوشته‌شده با Rust) که فایل‌های `.epub` را به فرمت `.azw3` کیندل تبدیل می‌کند و از کتاب‌های فارسی (راست‌به‌چپ) و انگلیسی به‌درستی پشتیبانی می‌کند؛ بدون نیاز به Calibre یا ابزارهای جانبی.

### امکانات

- **اجرای مستقل و آفلاین:** فقط یک فایل `.exe` بدون نیاز به نصب برنامه اضافه.
- **پشتیبانی از فارسی و انگلیسی:** زبان کتاب را به‌صورت خودکار تشخیص می‌دهد و چیدمان متن و جهت ورق‌زدن صفحات (RTL) را برای کیندل تنظیم می‌کند.
- **اصلاح حروف فارسی:** امکان تبدیل اختیاری «ي» و «ك» عربی به «ی» و «ک» فارسی.
- **افزودن فونت دلخواه:** می‌توانید فونت‌هایی مثل [وزیرمتن (Vazirmatn)](https://github.com/rastikerdar/vazirmatn) را داخل کتاب قرار دهید تا حروف فارسی روی کیندل خوانا و تمیز نمایش داده شوند.
- **رابط گرافیکی و خط فرمان:** هم با کشیدن و رها کردن (Drag & Drop) کار می‌کند و هم از طریق ترمینال.

### ساخت و اجرا

برای بیلد کردن پروژه به [Rust نسخه ۱.۸۵ یا بالاتر](https://rustup.rs) روی ویندوز نیاز دارید:

<div dir="ltr">

```powershell
cargo build --release
```

</div>

پس از ساخت، فایل `target\release\epub2azw3-win.exe` را اجرا کنید یا از خط فرمان استفاده کنید:

<div dir="ltr">

```powershell
.\target\release\epub2azw3-win.exe book.epub
.\target\release\epub2azw3-win.exe ketab.epub ketab.azw3 --persian --font Vazirmatn-Regular.ttf
```

</div>

> **نکته برای کیندل:** اگر هنگام تبدیل فونت فارسی اضافه کردید، در کیندل وارد منوی `Aa` شوید و گزینه **Publisher Font** را انتخاب کنید.

### لایسنس
تحت لایسنس [MIT](LICENSE) منتشر شده است.
</div>