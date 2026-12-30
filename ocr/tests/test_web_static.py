"""Static regression checks for web/index.html (T-024, T-025, T-052, T-058).

The Mini App is one HTML file with inline JS and no build step; these checks pin the
structural fixes (catch/finally blocks, error screen, pre-fetch key stripping) in the
shipped source. Run: ocr/.venv/Scripts/python.exe -m pytest ocr/tests/test_web_static.py -q
"""

import re
from pathlib import Path

WEB = Path(__file__).resolve().parents[2] / "web" / "index.html"


def _src():
    return WEB.read_text(encoding="utf-8")


def _handler(marker, end=r"(?:\n\s*\};|\n\})"):
    """Body of the handler starting at `marker` up to the closing `};` line."""
    src = _src()
    m = re.search(re.escape(marker) + r"(.*?)" + end, src, re.S)
    assert m, f"handler not found: {marker}"
    return m.group(0)


# --- T-024: uploadReceipt handles failure -------------------------------------

def test_t024_upload_receipt_catches_failure():
    body = _handler("async function uploadReceipt(file) {")
    assert "} catch (e) {" in body
    catch = body.split("} catch (e) {", 1)[1].split("} finally", 1)[0]
    assert "is-fail" in catch
    assert "Не вдалося розпізнати чек" in catch


# --- T-025: mutation handlers recover from API errors -------------------------

def _assert_handler_recovers(body, reenable):
    assert "try {" in body, "handler must wrap await in try"
    assert "catch (e)" in body, "handler must catch API errors"
    assert "toast(" in body.split("catch (e)", 1)[1], "failure must be shown to the user"
    assert reenable in body.split("catch (e)", 1)[1], f"{reenable} must run after failure"


def test_t025_add_to_shopping_recovers():
    _assert_handler_recovers(_handler("cta.onclick = async () => {"), "cta.disabled = false")


def test_t025_picker_add_recovers():
    body = _handler("b.onclick = async () => {")
    assert "catch (e)" in body and "finally" in body
    assert "b.disabled = false" in body.split("finally", 1)[1]


def test_t025_shopping_check_recovers():
    _assert_handler_recovers(_handler("check.onclick = async () => {"), "check.disabled = false")


def test_t025_pantry_toggle_recovers():
    _assert_handler_recovers(_handler("pantryBtn.onclick = async () => {"), "pantryBtn.disabled = false")


def test_t025_generate_recovers():
    _assert_handler_recovers(_handler("gen.onclick = async () => {"), "toast(")


def test_t025_add_form_keeps_input_on_failure():
    body = _handler("form.addEventListener('submit', async e => {", end=r"\n\s*\}\);")
    api_pos = body.index("await api('/api/shopping'")
    clear_pos = body.index("input.value = ''")
    assert api_pos < clear_pos, "input must be cleared only after the API call succeeds"
    catch = body.split("catch (err) {", 1)[1]
    assert "toast(" in catch


def test_t025_save_receipt_recovers():
    body = _handler("save.onclick = async () => {")
    assert "catch (e)" in body and "finally" in body
    fin = body.split("finally", 1)[1]
    assert "save.disabled = false" in fin
    assert "save.textContent = 'Зберегти зміни'" in fin


def test_t025_delete_receipt_recovers():
    body = _handler("del.onclick = async () => {")
    assert "catch (e)" in body
    catch = body.split("catch (e)", 1)[1]
    assert "del.disabled = false" in catch
    assert "toast(" in catch


# --- T-052: initial load failure renders an error with retry ------------------

def test_t052_load_failure_renders_error_and_retry():
    body = _handler("async function render() {")
    assert "throw e" not in body, "non-401 load failure must not escape render()"
    assert "Не вдалося завантажити" in body
    assert "Спробувати ще" in body
    assert "emptyState(" in body


# --- T-058: dev key stripped from URL before the auth request -----------------

def test_t058_dev_key_stripped_before_fetch():
    body = _handler("async function ensureAuth(tries) {")
    strip_pos = body.index("history.replaceState")
    fetch_pos = body.index("fetch('/api/auth'")
    assert strip_pos < fetch_pos, "key must be stripped from the URL before the exchange request"


def test_t058_dev_key_kept_in_local_variable():
    body = _handler("async function ensureAuth(tries) {")
    decl_pos = body.index("const devKey =")
    strip_pos = body.index("history.replaceState")
    assert decl_pos < strip_pos, "capture devKey before stripping it from the URL"
    assert "body: JSON.stringify(initData ? { init_data: initData } : { key: devKey })" in body
