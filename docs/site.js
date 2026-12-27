'use strict'
const $ = selector => document.querySelector(selector)
const all = selector => [...document.querySelectorAll(selector)]
let paused = matchMedia('(prefers-reduced-motion: reduce)').matches
const scenes = all('.scene')
function show(scene, index) {
  const panels = [...scene.querySelectorAll('.panel')]
  panels.forEach((panel,i) => panel.classList.toggle('active', index === i))
  scene.dataset.current = index
}
function motion() {
  document.body.classList.toggle('pause',paused)
  $('#motion').textContent = paused ? 'Play previews' : 'Pause previews'
  scenes.forEach(scene => {
    const active = scene.dataset.visible && !paused && !document.hidden
    scene.classList.toggle('running', Boolean(active))
    clearInterval(scene.tick)
    const total = scene.querySelectorAll('.panel').length
    if (active && total > 1 && !scene.closest('#sets,#switch') && !scene.matches('.tiles,.work')) {
      scene.tick = setInterval(() => show(scene, (Number(scene.dataset.current || 0)+1) % total),5200)
    }
  })
}
const observer = new IntersectionObserver(changes => {
  changes.forEach(({target,isIntersecting}) => target.dataset.visible = isIntersecting ? '1' : '')
  motion()
},{threshold:.19})
scenes.forEach(scene => observer.observe(scene))
$('.tiles .quick').classList.add('active')
$('#motion').onclick = () => { paused = !paused; motion() }
document.addEventListener('visibilitychange',motion)
motion()
function select(parent,fn) {
  const buttons = [...parent.querySelectorAll('button')]
  buttons.forEach((button,i) => {
    button.onclick = () => {
      buttons.forEach(b => b.setAttribute('aria-pressed',String(b === button)))
      fn(button,i)
    }
  })
}
all('.tabs').forEach(row => select(row,(button,i) => {
  const scene = $('#'+row.dataset.for+' .scene')
  show(scene,i)
  scene.setAttribute('aria-label',button.textContent+' preview')
  if (row.dataset.for === 'sets') scene.style.backgroundImage = 'url(assets/'+['lagoon','ember','fold','peach','orchid'][i%5]+'.webp)'
}))
const panel = $('.designer .panel')
let finish = 0
function update(delta) {
  finish = (finish + delta + 61)%61
  const id = finish - 1
  const hue = 185 + (id%12)*30
  const level = Math.floor(id/12)
  panel.style.background = finish ? 'linear-gradient(145deg,hsl('+hue+' '+(26+level*11)+'% '+(12+level*3.2)+'% / var(--alpha)),hsl('+(hue+14+level*13)+' 60% 12% / var(--alpha)))' : ''
  $('#finish').textContent = 'Finish '+(finish + 1)
}
$('#prev').onclick = () => update(-1)
$('#next').onclick = () => update(1)
select($('.colors'),(button,i) => {
  panel.style.setProperty('--rim',button.style.getPropertyValue('--chip'))
  panel.firstElementChild.style.filter='hue-rotate('+[0,-45,-92,-164,175,144,95,39][i]+'deg)'
})
$('#opacity').oninput = e => panel.style.setProperty('--alpha',e.target.value / 100)
$('#radius').oninput = e => panel.style.borderRadius = (e.target.value*.16)+'cqw'
