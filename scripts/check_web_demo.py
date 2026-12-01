#!/usr/bin/env python3
"""Exercise the built MineraProof site with Chromium (pip install playwright)."""

import argparse
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright


FIXTURES = Path(__file__).resolve().parents[1] / "backend/api-gateway/fixtures/demo-reports"
CASES = (
    ("Шинэ тайлан", "Таарсан, хүчинтэй", "MN-CU-2026-0001", 2),
    ("Өмнөх тайлан", "Шинэ хувилбараар солигдсон", "MN-CU-2026-0001", 1),
    ("Таарахгүй файл", "Бүртгэлтэй PDF-тэй таарахгүй", "MN-CU-2026-0001", None),
    ("Хүчингүй тайлан", "Хүчингүй болгосон", "MN-CU-2026-0002", 2),
)


def check_demo(browser, base, width):
    page = browser.new_page(viewport={"width": width, "height": 850})
    errors, unexpected_requests = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))

    def isolate(route):
        req = route.request
        if not req.url.startswith(base + "/"):
            unexpected_requests.append(req.url)
            route.abort()
        else:
            if req.method not in {"GET", "HEAD"} or req.post_data is not None:
                unexpected_requests.append(req.method + " " + urlsplit(req.url).path)
            route.continue_()

    page.route("**/*", isolate)
    try:
        page.goto(base, wait_until="networkidle")
        expect(page.get_by_role("heading", name="Зөв ачилт. Зөв тайлан.")).to_be_visible()
        page.get_by_role("link", name="Жишээ паспорт", exact=True).click()
        expect(page.get_by_text("Зохиомол демо өгөгдөл.", exact=False)).to_be_visible()
        page.get_by_role("link", name="Энэ ачилтын PDF шалгах").click()
        expect(page.get_by_label("Ачилтын дугаар / MV лиценз")).to_have_value(CASES[0][2])
        for label, expected, lot, revision in CASES:
            page.get_by_role("button", name=label, exact=True).click()
            status = page.get_by_role("status")
            expect(status).to_contain_text(expected)
            expect(status).to_contain_text(lot)
            if revision is not None:
                expect(status).to_contain_text(f"Rev.{revision}")
        page.get_by_role("button", name="Өмнөх тайлан", exact=True).click()
        expect(status).to_contain_text("Шинэ хувилбараар солигдсон")
        page.get_by_label("Ачилтын дугаар / MV лиценз").fill("MV-000002")
        page.get_by_label("Шалгах PDF").set_input_files(FIXTURES / "assay-rev1-syn.pdf")
        page.get_by_role("button", name="Тайлан шалгах", exact=True).click()
        expect(status).to_contain_text("Шинэ хувилбараар солигдсон")
        expect(status).to_contain_text("MN-CU-2026-0002")
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), "horizontal overflow"
        assert not errors, errors
        assert not unexpected_requests, unexpected_requests
    finally:
        page.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--demo", required=True)
    parser.add_argument("--normal", required=True, help="same build with demo disabled")
    parser.add_argument("--chromium")
    args = parser.parse_args()
    with sync_playwright() as playwright:
        options = {"executable_path": args.chromium} if args.chromium else {}
        browser = playwright.chromium.launch(**options)
        try:
            for width in (390, 1440):
                check_demo(browser, args.demo.rstrip("/"), width)
            page = browser.new_page()
            page.goto(args.normal.rstrip("/") + "/verify")
            expect(page.get_by_role("heading", name="Дөрвөн жишээ")).to_have_count(0)
            assert page.request.get(args.normal.rstrip("/") + "/api/demo/reports/current").status == 404
            page.goto(args.normal.rstrip("/") + "/buyer", wait_until="domcontentloaded")
            expect(page).to_have_url(args.normal.rstrip("/") + "/login")
        finally:
            browser.close()
    print("PASS: desktop/mobile four PDF cases, real file input, no upload/external requests, normal web isolation.")


if __name__ == "__main__":
    main()
