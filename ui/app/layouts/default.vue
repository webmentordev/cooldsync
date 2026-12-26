<template>
    <div class="h-dvh flex flex-col bg-bg text-fg">
        <header class="h-14 shrink-0 flex items-center gap-2 px-4 border-b border-line bg-bg">
            <AppIcon name="cloud" class="w-6 h-6 text-primary" />
            <span class="font-semibold tracking-tight">Cooldsync</span>
            <div class="flex-1" />

            <div ref="menuRoot" class="relative">
                <button
                    class="w-8 h-8 rounded-full border border-primary/30 bg-primary-light text-primary hover:border-primary flex items-center justify-center text-sm font-medium uppercase transition-colors"
                    @click="menuOpen = !menuOpen">
                    {{ me?.username?.[0] }}
                </button>
                <div v-if="menuOpen" class="menu z-40 mt-2 w-60">
                    <div class="px-3 py-2 mb-1 border-b border-line">
                        <p class="text-sm font-medium truncate">{{ me?.username }}</p>
                        <p class="text-xs text-muted truncate">{{ me?.email }}</p>
                    </div>
                    <button class="menu-item" @click="logout">
                        <AppIcon name="logout" class="w-4 h-4 text-muted" />
                        Log out
                    </button>
                </div>
            </div>
        </header>

        <div class="flex-1 min-h-0 flex flex-col md:flex-row">
            <nav
                class="shrink-0 md:w-60 flex md:flex-col gap-1 p-2 overflow-x-auto border-b md:border-b-0 md:border-r border-line bg-bg">
                <NuxtLink v-for="item in items" :key="item.to" :to="item.to"
                    class="flex items-center gap-3 px-3 h-9 shrink-0 rounded-md text-sm whitespace-nowrap transition-colors"
                    :class="route.path === item.to ? 'bg-raised text-fg font-medium [&>svg]:text-primary' : 'text-muted hover:bg-surface hover:text-fg'">
                    <AppIcon :name="item.icon" class="w-4 h-4" />
                    {{ item.label }}
                </NuxtLink>
            </nav>

            <main class="flex-1 min-w-0 overflow-y-auto">
                <slot />
            </main>
        </div>
    </div>
</template>

<script setup>
const route = useRoute()
const { logout } = useAuth()
const { me } = useMe()

const menuOpen = ref(false)
const menuRoot = ref(null)
onClickOutside(menuRoot, () => (menuOpen.value = false))

const items = computed(() => {
    const list = [
        { to: '/', label: 'All files', icon: 'folder' },
        { to: '/shared', label: 'Shared with you', icon: 'people' },
    ]
    if (me.value?.role === 'admin') {
        list.push({ to: '/users', label: 'Users', icon: 'person' })
        list.push({ to: '/tokens', label: 'API tokens', icon: 'key' })
        list.push({ to: '/settings', label: 'Settings', icon: 'edit' })
        list.push({ to: '/logs', label: 'Activity logs', icon: 'history' })
        list.push({ to: '/http-logs', label: 'HTTP logs', icon: 'globe' })
    }
    return list
})
</script>