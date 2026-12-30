package space.nazarii.kazanok.data

import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * The HTTP surface, one function per route. Every call is blocking and runs on Dispatchers.IO;
 * failures throw [Http] carrying the status, so the UI can show "HTTP 405" instead of a lie.
 */
object Api {
    const val BASE = "https://kazanok.nazarii.space"

    /** A non-2xx answer, or a 200 that was the SPA fallback instead of JSON. */
    class Http(val code: Int, val path: String, note: String = "") :
        Exception("HTTP $code $path" + if (note.isBlank()) "" else " — $note")

    fun health(timeoutMs: Int = 8000): Boolean = runCatching {
        JSONObject(request("GET", "/api/health", null, null, timeoutMs)).optBoolean("ok", false)
    }.getOrDefault(false)

    fun bootstrap(token: String, timeoutMs: Int = 15000): String =
        request("GET", "/api/bootstrap", token, null, timeoutMs)

    /** The only account is the owner's; no registration and no reset flow by design. */
    fun login(email: String, password: String): String =
        loginAccount(email, password).optString("token").ifBlank { error("login: response has no token") }

    /** Login; the answer carries the token and the account id the local document must belong to. */
    fun loginAccount(email: String, password: String): JSONObject {
        val body = JSONObject().put("email", email).put("password", password).toString()
        return JSONObject(request("POST", "/api/auth/login", null, body, 15000))
    }

    fun logout(token: String) {
        runCatching { request("POST", "/api/auth/logout", token, "{}", 8000) }
    }

    fun plan(token: String): String = json("GET", "/api/plan", token, null)

    fun planSet(token: String, date: String, slug: String, portions: Double): String = json(
        "POST", "/api/plan", token,
        JSONObject().put("date", date).put("slug", slug).put("portions", portions).toString(),
    )

    fun planDelete(token: String, date: String): String =
        json("DELETE", "/api/plan", token, JSONObject().put("date", date).toString())

    fun shopping(token: String): String = json("GET", "/api/shopping", token, null)

    fun shoppingAdd(token: String, items: JSONArray): String =
        json("POST", "/api/shopping", token, JSONObject().put("items", items).toString())

    fun shoppingPatch(token: String, id: Long, body: JSONObject): String =
        json("PATCH", "/api/shopping/$id", token, body.toString())

    /** Rebuilds the plan-sourced half of the list server-side; the response is the whole list. */
    fun shoppingGenerate(token: String, dates: List<String>): String = json(
        "POST", "/api/shopping/generate", token, JSONObject().put("dates", JSONArray(dates)).toString(),
    )

    fun receipts(token: String, month: String): String = json("GET", "/api/receipts?month=$month", token, null)

    fun stats(token: String, month: String): String = json("GET", "/api/stats?month=$month", token, null)

    fun syncState(token: String): String = json("GET", "/api/sync/state", token, null)

    fun syncPull(token: String, since: Long, limit: Int = 200): String =
        json("GET", "/api/sync/pull?since=$since&limit=$limit", token, null)

    fun syncPush(token: String, ops: JSONArray): String =
        json("POST", "/api/sync/push", token, JSONObject().put("ops", ops).toString())

    fun snapshot(token: String, body: String): String = json("POST", "/api/snapshot", token, body)

    fun snapshotLatest(token: String): String = json("GET", "/api/snapshot/latest", token, null)

    /** POST /api/receipts takes the raw photo in a multipart field named `photo`. */
    fun receiptUpload(token: String, bytes: ByteArray, name: String): String {
        val boundary = "----kazanok${System.nanoTime()}"
        val head = (
            "--$boundary\r\n" +
                "Content-Disposition: form-data; name=\"photo\"; filename=\"$name\"\r\n" +
                "Content-Type: image/jpeg\r\n\r\n"
            ).toByteArray()
        val tail = "\r\n--$boundary--\r\n".toByteArray()
        val conn = URL(BASE + "/api/receipts").openConnection() as HttpURLConnection
        return try {
            conn.requestMethod = "POST"
            conn.connectTimeout = 15000
            conn.readTimeout = 120000
            conn.setRequestProperty("accept", "application/json")
            conn.setRequestProperty("authorization", "Bearer $token")
            conn.setRequestProperty("content-type", "multipart/form-data; boundary=$boundary")
            conn.setFixedLengthStreamingMode(head.size + bytes.size + tail.size)
            conn.doOutput = true
            conn.outputStream.use { out ->
                out.write(head)
                out.write(bytes)
                out.write(tail)
            }
            read(conn, "/api/receipts")
        } finally {
            conn.disconnect()
        }
    }

    /** A 200 from the SPA fallback is HTML; treating it as JSON would invent data. */
    private fun json(method: String, path: String, token: String?, body: String?): String {
        val text = request(method, path, token, body, 20000)
        val first = text.firstOrNull { !it.isWhitespace() }
        if (first != '{' && first != '[') throw Http(200, path, "not JSON")
        return text
    }

    private fun request(method: String, path: String, token: String?, body: String?, timeoutMs: Int): String {
        val conn = URL(BASE + path).openConnection() as HttpURLConnection
        return try {
            conn.requestMethod = method
            conn.connectTimeout = timeoutMs
            conn.readTimeout = timeoutMs
            conn.setRequestProperty("accept", "application/json")
            if (token != null) conn.setRequestProperty("authorization", "Bearer $token")
            if (body != null) {
                conn.doOutput = true
                conn.setRequestProperty("content-type", "application/json")
                conn.outputStream.use { it.write(body.toByteArray()) }
            }
            read(conn, path)
        } finally {
            conn.disconnect()
        }
    }

    private fun read(conn: HttpURLConnection, path: String): String {
        val code = conn.responseCode
        val text = (if (code in 200..299) conn.inputStream else conn.errorStream)
            ?.bufferedReader()?.use { it.readText() }.orEmpty()
        if (code !in 200..299) throw Http(code, path)
        return text
    }
}
