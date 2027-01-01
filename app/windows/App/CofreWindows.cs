using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;
using Objetivos.Nucleo;

namespace Objetivos.App;

/// <summary>Guarda a sessão no Gerenciador de Credenciais do Windows.</summary>
public sealed partial class CofreWindows(string nome) : ICofre
{
    private const int Generica = 1, NesteComputador = 2, NaoEncontrada = 1168;

    [StructLayout(LayoutKind.Sequential)]
    private struct Credencial
    {
        public int Flags, Tipo;
        public nint Alvo, Comentario;
        public long Gravada;
        public int Tamanho;
        public nint Segredo;
        public int Persistencia, Atributos;
        public nint ListaAtributos, Apelido, Usuario;
    }

    [LibraryImport("advapi32", EntryPoint = "CredReadW", StringMarshalling = StringMarshalling.Utf16, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool CredRead(string alvo, int tipo, int flags, out nint credencial);

    [LibraryImport("advapi32", EntryPoint = "CredWriteW", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool CredWrite(in Credencial credencial, int flags);

    [LibraryImport("advapi32", EntryPoint = "CredDeleteW", StringMarshalling = StringMarshalling.Utf16, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool CredDelete(string alvo, int tipo, int flags);

    [LibraryImport("advapi32")]
    private static partial void CredFree(nint credencial);

    public string? Ler()
    {
        if (!CredRead(nome, Generica, 0, out var p))
            return Marshal.GetLastPInvokeError() == NaoEncontrada ? null : throw new Win32Exception();
        try
        {
            var c = Marshal.PtrToStructure<Credencial>(p);
            return Marshal.PtrToStringUTF8(c.Segredo, c.Tamanho);
        }
        finally { CredFree(p); }
    }

    public void Gravar(string token)
    {
        var bytes = Encoding.UTF8.GetBytes(token);
        nint alvo = Marshal.StringToHGlobalUni(nome), segredo = Marshal.AllocHGlobal(bytes.Length);
        try
        {
            Marshal.Copy(bytes, 0, segredo, bytes.Length);
            var c = new Credencial { Tipo = Generica, Alvo = alvo, Usuario = alvo, Segredo = segredo, Tamanho = bytes.Length, Persistencia = NesteComputador };
            if (!CredWrite(c, 0)) throw new Win32Exception();
        }
        finally
        {
            Marshal.FreeHGlobal(alvo);
            Marshal.FreeHGlobal(segredo);
        }
    }

    public void Apagar()
    {
        if (!CredDelete(nome, Generica, 0) && Marshal.GetLastPInvokeError() != NaoEncontrada) throw new Win32Exception();
    }
}
