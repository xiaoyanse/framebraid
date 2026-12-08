"""分发归档的打包检出绑定：HEAD 提交核对；正式口径另要求工作树干净。"""
import subprocess


def checkout_commit(root):
    return subprocess.check_output(["git", "-C", str(root), "rev-parse", "HEAD"], text=True).strip()


def dirty_checkout(root):
    return bool(subprocess.check_output(["git", "-C", str(root), "status", "--porcelain"],
                                        text=True).strip())


def require_sdk_checkout(root, record_commit, *, formal):
    checkout = checkout_commit(root)
    if record_commit != checkout:
        if formal:
            raise ValueError("formal release SDK build record does not match the packaging checkout")
        raise ValueError("public preview build record does not match checkout")
    if formal and dirty_checkout(root):
        raise ValueError("formal release packaging requires a clean checkout")
