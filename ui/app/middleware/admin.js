export default defineNuxtRouteMiddleware(async () => {
    const { isLoggedIn } = useAuth()
    if (!isLoggedIn.value) return navigateTo('/login')

    const { me, load } = useMe()
    if (!me.value) await load()
    if (me.value.role !== 'admin') return navigateTo('/')
})