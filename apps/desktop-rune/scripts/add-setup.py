import io
p = 'src/app.rs'
s = io.open(p, encoding='utf-8').read()
marker = '/// 运行入口参数（`main.rs` 只做装配）。'
fn = '''/// 注入图片缓存需要的 waker（窗口首帧前调用一次）。
fn setup_images(app: &mut QraftApp, waker: Waker) {
    app.image_cache = Some(ImageCache::new(waker));
}

'''
if marker not in s:
    print('marker missing')
else:
    s = s.replace(marker, fn + marker)
io.open(p, 'w', encoding='utf-8').write(s)
print('done')
