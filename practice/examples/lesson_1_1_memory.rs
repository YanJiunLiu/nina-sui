use std::mem::{align_of, size_of};

/// 自訂結構：用來追蹤記憶體何時被系統自動釋放 (Drop)
struct MemoryProbe {
    name: String,
}

impl Drop for MemoryProbe {
    fn drop(&mut self) {
        println!("[Drop 觸發] 釋放記憶體資源: {}", self.name);
    }
}

/// 這個函式會「奪取」傳入參數的所有權 (Move)
fn take_ownership(probe: MemoryProbe) {
    println!("  -> 進入 take_ownership 函式內部，收到: {}", probe.name);
    // probe 會在這個右大括號 `}` 結束時立刻被 drop！
}

fn main() {
    println!("=== 實驗 A：觀察 Stack 與 Heap 的實體記憶體位址 ===");
    let num_a: i64 = 42;
    let num_b = num_a; // Copy：發生 Stack 位元組複製

    println!(
        "i64 大小: {} bytes, 對齊: {} bytes",
        size_of::<i64>(),
        align_of::<i64>()
    );
    println!("num_a Stack 位址: {:p}, 值: {}", &num_a, num_a);
    println!("num_b Stack 位址: {:p}, 值: {}\n", &num_b, num_b);

    let s1 = String::from("nina-sui");
    println!(
        "s1 控制塊 Stack 位址: {:p} (大小: {} bytes)",
        &s1,
        size_of::<String>()
    );
    println!("s1 內容 Heap 位址:    {:p}", s1.as_ptr());

    // 所有權轉移 (Move)
    let s2 = s1;
    println!("s2 控制塊 Stack 位址: {:p} (新的 Stack 槽位)", &s2);
    println!(
        "s2 內容 Heap 位址:    {:p} (完全不變，零 Heap 複製)",
        s2.as_ptr()
    );

    // 深拷貝 (Clone)
    let s3 = s2.clone();
    println!("s3 控制塊 Stack 位址: {:p}", &s3);
    println!(
        "s3 內容 Heap 位址:    {:p} (配置全新的 Heap 記憶體)\n",
        s3.as_ptr()
    );

    println!("=== 實驗 B：觀察 Ownership 轉移與 Drop 釋放順序 ===");
    let p1 = MemoryProbe {
        name: String::from("探針 1號 (會被 Move 進函式)"),
    };
    let p2 = MemoryProbe {
        name: String::from("探針 2號 (留在 main 函式)"),
    };

    println!("準備呼叫 take_ownership(p1)...");
    take_ownership(p1);
    println!("take_ownership 呼叫結束，準備離開 main 函式...");
}
