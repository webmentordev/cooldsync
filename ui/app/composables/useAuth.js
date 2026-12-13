export const useAuth = () => {
    const config = useRuntimeConfig()
    const token = useCookie('token', {
        maxAge: 60 * 60 * 3600,
        sameSite: 'lax',
    })
    const me = useState('me', () => null)

    const isLoggedIn = computed(() => !!token.value)

    async function login(login, password) {
        const data = await $fetch('/auth/login', {
            baseURL: config.public.apiBase,
            method: 'POST',
            body: { login, password },
        })
        me.value = null
        token.value = data.token
    }

    async function logout() {
        token.value = null
        me.value = null
        await navigateTo('/login')
    }

    return { token, isLoggedIn, login, logout }
}