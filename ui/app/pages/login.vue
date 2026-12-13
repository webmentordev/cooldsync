<template>
    <div class="min-h-screen flex items-center justify-center bg-gray-100">
        <form class="w-full max-w-sm bg-white p-8 rounded-xl shadow-lg flex flex-col gap-4" @submit.prevent="submit">
            <h1 class="text-2xl font-semibold text-center">Login</h1>

            <input v-model="login" type="text" placeholder="Email or username" required
                class="px-3 py-2 border border-gray-300 rounded-lg outline-none focus:border-indigo-600" />
            <input v-model="password" type="password" placeholder="Password" required
                class="px-3 py-2 border border-gray-300 rounded-lg outline-none focus:border-indigo-600" />

            <p v-if="error" class="text-sm text-center text-red-600">{{ error }}</p>

            <button type="submit" :disabled="loading"
                class="py-2 text-white bg-indigo-600 rounded-lg hover:bg-indigo-700 disabled:opacity-60 disabled:cursor-not-allowed">
                {{ loading ? 'Signing in...' : 'Sign in' }}
            </button>
        </form>
    </div>
</template>

<script setup>
definePageMeta({ layout: false, middleware: 'guest' })

const { login: signIn } = useAuth()

const login = ref('')
const password = ref('')
const error = ref('')
const loading = ref(false)

async function submit() {
    error.value = ''
    loading.value = true

    try {
        await signIn(login.value, password.value)
        await navigateTo('/')
    } catch (e) {
        error.value = e?.data?.error || 'Cannot reach the server'
    } finally {
        loading.value = false
    }
}
</script>