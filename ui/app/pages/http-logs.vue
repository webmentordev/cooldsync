<template>
    <div class="min-h-screen bg-bg">
        <div class="bar">
            <h1 class="flex-1 font-medium">HTTP logs</h1>
            <button class="btn btn-ghost" @click="refresh">Refresh</button>
        </div>

        <div class="p-4 flex flex-col gap-6">
            <p v-if="error" class="alert">{{ error }}</p>

            <details class="card p-5">
                <summary class="cursor-pointer font-medium">Using a reverse proxy? Read this before blocking IPs
                </summary>
                <div class="mt-3 flex flex-col gap-3 text-sm text-muted">
                    <p>Behind a proxy, every visitor shows the proxy’s IP unless you set it up as below.</p>
                    <ol class="flex flex-col gap-1 pl-5 list-decimal">
                        <li>Add <code class="font-mono text-primary">TRUST_PROXY=1</code> to your environment and
                            restart Cooldsync.</li>
                        <li>Make the proxy send <code class="font-mono text-primary">X-Forwarded-For</code>. Caddy does
                            this by default. For nginx, add this inside your location block:</li>
                    </ol>
                    <pre
                        class="p-4 rounded-md border border-line bg-bg font-mono text-xs overflow-x-auto">proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;</pre>
                    <ol start="3" class="flex flex-col gap-1 pl-5 list-decimal">
                        <li>Make sure the Cooldsync port is reachable only through the proxy. Otherwise visitors can
                            fake their IP and get around a block.</li>
                        <li>Open this page again and check that new requests show different visitors’ real IPs.</li>
                    </ol>
                    <p>Only one proxy is supported. With Cloudflare in front of nginx, configure nginx to restore the
                        visitor’s real IP, or you will see and block Cloudflare’s addresses.</p>
                </div>
            </details>

            <div class="card flex flex-col gap-3 p-5">
                <div class="flex items-center gap-2">
                    <h2 class="flex-1 font-medium">Traffic</h2>
                    <button class="btn" :class="hourly ? 'btn-primary' : 'btn-ghost'" @click="setRange(true)">24
                        hours</button>
                    <button class="btn" :class="hourly ? 'btn-ghost' : 'btn-primary'" @click="setRange(false)">
                        {{ days }} {{ days === 1 ? 'day' : 'days' }}
                    </button>
                </div>
                <div class="flex gap-4 text-xs text-muted">
                    <span class="flex items-center gap-1"><span class="w-2 h-2 bg-primary" /> Unique IPs</span>
                    <span class="flex items-center gap-1"><span class="w-2 h-2 bg-line" /> Requests</span>
                </div>

                <div v-for="chart in charts" :key="chart.key" class="flex flex-col gap-1">
                    <span class="font-mono text-xs text-muted">max {{ chart.max }}</span>
                    <div class="flex items-end h-24 border-b border-line"
                        :class="series.length > 60 ? 'gap-0' : 'gap-1'">
                        <div v-for="b in series" :key="b.key" class="flex-1 rounded-t" :class="chart.color"
                            :style="{ height: (b[chart.key] / chart.max) * 100 + '%' }"
                            :title="`${b.label}: ${b.requests} requests from ${b.visitors} IPs`" />
                    </div>
                </div>
                <div class="flex justify-between font-mono text-xs text-muted">
                    <span>{{ series[0]?.label }}</span>
                    <span>{{ series.at(-1)?.label }}</span>
                </div>
            </div>

            <div class="card divide-y divide-line">
                <h2 class="px-4 py-3 font-medium">Top visitors</h2>
                <p v-if="!visitors.length" class="p-6 text-center text-sm text-muted">No visitors yet</p>
                <div v-for="v in visitors.slice(0, visitorLimit)" :key="v.ip" class="flex items-center gap-3 px-4 py-2">
                    <button class="flex-1 min-w-0 text-left" @click="filterBy(v.ip)">
                        <span class="block font-mono text-sm truncate">{{ v.ip }}</span>
                        <span class="block text-xs text-muted truncate">
                            {{ v.users || 'Not signed in' }} &middot; {{ v.requests }} requests &middot; {{ v.errors }}
                            errors &middot; last seen {{ formatDate(v.last_seen) }}
                        </span>
                    </button>
                    <span v-if="v.blocked" class="text-xs text-red-400">Blocked</span>
                    <button v-else class="btn btn-ghost hover:text-red-400" @click="block(v.ip)">Block</button>
                </div>
                <div v-if="visitors.length > 5" class="flex justify-center gap-2 px-4 py-2">
                    <button v-if="visitors.length > visitorLimit" class="btn btn-ghost" @click="visitorLimit += 10">
                        Load more ({{ visitors.length - visitorLimit }})
                    </button>
                    <button v-if="visitorLimit > 5" class="btn btn-ghost" @click="visitorLimit = 5">Show less</button>
                </div>
            </div>

            <div class="card flex flex-col gap-3 p-5">
                <h2 class="font-medium">Blocked IPs and subnets</h2>
                <p class="text-sm text-muted">Enter one address, or a subnet such as 203.0.113.0/24. The widest
                    allowed ranges are /16 for IPv4 and /48 for IPv6.</p>
                <form class="flex flex-col sm:flex-row gap-2" @submit.prevent="block(newIp, reason)">
                    <input v-model="newIp" type="text" required placeholder="IP address or subnet"
                        class="field flex-1" />
                    <input v-model="reason" type="text" placeholder="Reason (optional)" class="field flex-1" />
                    <button type="submit" class="btn btn-primary">Block</button>
                </form>
                <div v-for="b in blocks.slice(0, blockLimit)" :key="b.ip" class="flex items-center gap-3">
                    <span class="flex-1 min-w-0">
                        <span class="block font-mono text-sm truncate">{{ b.ip }}</span>
                        <span class="block text-xs text-muted truncate">
                            {{ b.reason || 'No reason' }} &middot; by {{ b.created_by }}
                        </span>
                    </span>
                    <button class="btn btn-ghost" @click="unblock(b.ip)">Unblock</button>
                </div>
                <div v-if="blocks.length > 5" class="flex justify-center gap-2">
                    <button v-if="blocks.length > blockLimit" class="btn btn-ghost" @click="blockLimit += 10">
                        Load more ({{ blocks.length - blockLimit }})
                    </button>
                    <button v-if="blockLimit > 5" class="btn btn-ghost" @click="blockLimit = 5">Show less</button>
                </div>
            </div>

            <div class="card">
                <div class="flex flex-wrap items-center gap-3 px-4 py-3 border-b border-line">
                    <h2 class="flex-1 font-medium">Requests</h2>
                    <input v-model="ipFilter" type="text" placeholder="Filter by IP" class="field w-48"
                        @keyup.enter="applyFilters" />
                    <label class="flex items-center gap-2 text-sm text-muted">
                        <input v-model="errorsOnly" type="checkbox" class="accent-primary" @change="applyFilters" />
                        Errors only
                    </label>
                </div>
                <div class="overflow-x-auto">
                    <table class="w-full text-xs font-mono whitespace-nowrap">
                        <thead class="text-muted uppercase text-left">
                            <tr>
                                <th v-for="h in headings" :key="h" class="px-4 py-2 font-normal">{{ h }}</th>
                            </tr>
                        </thead>
                        <tbody>
                            <tr v-for="r in rows" :key="r.id" class="border-t border-line">
                                <td class="px-4 py-2">{{ formatDate(r.created_at) }}</td>
                                <td class="px-4 py-2">{{ r.ip }}</td>
                                <td class="px-4 py-2">{{ r.username || '-' }}</td>
                                <td class="px-4 py-2" :class="r.status >= 400 ? 'text-red-400' : 'text-primary'">
                                    {{ r.status }}
                                </td>
                                <td class="px-4 py-2 max-w-xs truncate" :title="r.path">{{ r.method }} {{ r.path }}</td>
                                <td class="px-4 py-2">{{ r.duration_ms }} ms</td>
                                <td class="px-4 py-2 max-w-xs truncate" :title="r.user_agent">{{ r.user_agent || '-' }}
                                </td>
                            </tr>
                        </tbody>
                    </table>
                </div>
                <div class="flex items-center justify-end gap-3 px-4 py-3 text-sm text-muted">
                    <span>Page {{ page }} of {{ pages }}</span>
                    <button class="btn btn-ghost" :disabled="page <= 1" @click="goTo(page - 1)">Previous</button>
                    <button class="btn btn-ghost" :disabled="page >= pages" @click="goTo(page + 1)">Next</button>
                </div>
            </div>
        </div>
    </div>
</template>

<script setup>
definePageMeta({ middleware: 'admin' })

const api = useApi()

const headings = ['Time', 'IP', 'User', 'Status', 'Request', 'Duration', 'User agent']
const hourly = ref(true)
const buckets = ref([])
const visitors = ref([])
const blocks = ref([])
const visitorLimit = ref(5)
const blockLimit = ref(5)
const rows = ref([])
const total = ref(0)
const pageSize = ref(50)
const page = ref(1)
const ipFilter = ref('')
const errorsOnly = ref(false)
const newIp = ref('')
const reason = ref('')
const error = ref('')
const days = ref(10)

const pages = computed(() => Math.max(1, Math.ceil(total.value / pageSize.value)))

const series = computed(() => {
    const found = new Map(buckets.value.map((b) => [b.bucket, b]))
    const count = hourly.value ? 25 : days.value + 1
    const step = hourly.value ? 3600000 : 86400000

    return Array.from({ length: count }, (_, i) => {
        const iso = new Date(Date.now() - (count - 1 - i) * step).toISOString()
        const key = hourly.value ? iso.slice(0, 13).replace('T', ' ') : iso.slice(0, 10)
        const label = hourly.value
            ? new Date(iso.slice(0, 13) + ':00:00Z').toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
            : key
        return { key, label, requests: found.get(key)?.requests ?? 0, visitors: found.get(key)?.visitors ?? 0 }
    })
})

const charts = computed(() =>
    [
        { key: 'visitors', color: 'bg-primary' },
        { key: 'requests', color: 'bg-line' },
    ].map((c) => ({ ...c, max: Math.max(1, ...series.value.map((b) => b[c.key])) })),
)

function formatDate(value) {
    return new Date(value.replace(' ', 'T') + 'Z').toLocaleString()
}

function describe(value) {
    const [address, prefix] = value.trim().split('/')
    if (!prefix || address.includes(':')) return value.trim()
    const count = 2 ** (32 - Number(prefix))
    return `${value.trim()} (${count.toLocaleString()} addresses)`
}

async function run(fn) {
    error.value = ''
    try {
        await fn()
    } catch (e) {
        error.value = e?.data?.error || 'Something went wrong'
    }
}

async function loadStats() {
    const data = await api('/api/http-logs/stats', { query: { hourly: hourly.value } })
    buckets.value = data.buckets
    visitors.value = data.visitors
}

async function loadRows() {
    const data = await api('/api/http-logs', {
        query: { page: page.value, ip: ipFilter.value.trim(), errors: errorsOnly.value },
    })
    rows.value = data.rows
    total.value = data.total
    pageSize.value = data.page_size
}

async function loadBlocks() {
    blocks.value = await api('/api/ip-blocks')
}

async function loadSettings() {
    days.value = (await api('/api/settings/logs')).retention_days
}

function refresh() {
    return run(() => Promise.all([loadSettings(), loadStats(), loadRows(), loadBlocks()]))
}

function setRange(value) {
    hourly.value = value
    visitorLimit.value = 5
    run(loadStats)
}

function goTo(value) {
    page.value = value
    run(loadRows)
}

function applyFilters() {
    goTo(1)
}

function filterBy(ip) {
    ipFilter.value = ip
    applyFilters()
}

function block(ip, note) {
    if (!confirm(`Block ${describe(ip)}? Blocked addresses cannot use this server.`)) return
    run(async () => {
        await api('/api/ip-blocks', { method: 'POST', body: { ip, reason: note || null } })
        newIp.value = ''
        reason.value = ''
        await Promise.all([loadBlocks(), loadStats()])
    })
}

function unblock(ip) {
    run(async () => {
        await api(`/api/ip-blocks/${encodeURIComponent(ip)}`, { method: 'DELETE' })
        await Promise.all([loadBlocks(), loadStats()])
    })
}

onMounted(refresh)
</script>