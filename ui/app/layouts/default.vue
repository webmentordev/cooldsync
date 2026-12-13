<template>
    <div class="min-h-screen bg-gray-100">
        <NuxtLoadingIndicator />
        <nav class="bg-white shadow">
            <div class="max-w-4xl mx-auto px-4 h-14 flex items-center gap-6">
                <span class="font-semibold text-indigo-600">Cooldsync</span>
                <NuxtLink to="/" class="text-gray-600 hover:text-gray-900" active-class="!text-indigo-600">My files
                </NuxtLink>
                <NuxtLink to="/shared" class="text-gray-600 hover:text-gray-900" active-class="!text-indigo-600">Shared
                    with me</NuxtLink>
                <NuxtLink v-if="me?.role === 'admin'" to="/users" class="text-gray-600 hover:text-gray-900"
                    active-class="!text-indigo-600">Users</NuxtLink>
                <div class="flex-1" />
                <span class="text-sm text-gray-500">{{ me?.username }}</span>
                <button class="text-sm text-gray-600 hover:text-red-600" @click="logout">Logout</button>
            </div>
        </nav>
        <main class="max-w-4xl mx-auto px-4 py-6">
            <slot />
        </main>
    </div>
</template>

<script setup>
const { logout } = useAuth()
const { me } = useMe()
</script>