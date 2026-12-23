// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
// ward-beck-aes70: an AES70 (Open Control Architecture) controller, the transmitting side. It works with the Tap's
// device and with any other AES70 device that serves OCP.1 (Open Control Protocol 1) on TCP (Transmission Control
// Protocol). An object is named by its role; on the Tap the role is the parameter's path.

using System.Globalization;
using System.Net;
using DeusO.AES70;
using DeusO.AES70.Controller;

const string Usage = """
    ward-beck-aes70 HOST PORT list [WORDS]        every object: number, role, class
    ward-beck-aes70 HOST PORT get ROLE            one value
    ward-beck-aes70 HOST PORT set ROLE VALUE      send a value
    ward-beck-aes70 HOST PORT watch ROLE...       print each change until Control-C
    ward-beck-aes70 HOST PORT verify              read every object; exit 1 when one fails
    """;

if (args.Length < 3 || !int.TryParse(args[1], out var port))
{
    Console.Error.WriteLine(Usage);
    return 2;
}

var addresses = await Dns.GetHostAddressesAsync(args[0], System.Net.Sockets.AddressFamily.InterNetwork);
var device = await Device.Connect(addresses[0], port, 5000);
var tree = await device.GetAllObjects();

var objects = new List<(string Role, OcaRootBase Item)>();
foreach (var group in tree.Select(node => node.Item).OfType<OcaRootBase>().Where(item => item is not OcaBlockBase).Chunk(64))
{
    var roles = await Task.WhenAll(group.Select(item => item.GetRole()));
    objects.AddRange(roles.Zip(group));
}

OcaRootBase Named(string role) =>
    objects.FirstOrDefault(entry => entry.Role == role).Item ?? throw new ArgumentException($"no object with the role {role}");

async Task<string> Read(OcaRootBase item) => item switch
{
    OcaBooleanActuator actuator => (await actuator.GetSetting()).ToString().ToLowerInvariant(),
    OcaFloat32Actuator actuator => (await actuator.GetSetting()).Item1.ToString(CultureInfo.InvariantCulture),
    OcaStringActuator actuator => await actuator.GetSetting(),
    OcaSwitch actuator => await actuator.GetPositionName((await actuator.GetPosition()).Item1),
    _ => throw new NotSupportedException(item.GetType().Name),
};

async Task Send(OcaRootBase item, string value)
{
    switch (item)
    {
        case OcaBooleanActuator actuator:
            await actuator.SetSetting(bool.Parse(value));
            break;
        case OcaFloat32Actuator actuator:
            await actuator.SetSetting(float.Parse(value, CultureInfo.InvariantCulture));
            break;
        case OcaStringActuator actuator:
            await actuator.SetSetting(value);
            break;
        case OcaSwitch actuator:
            var positions = await actuator.GetPosition();
            for (var position = positions.Item2; position <= positions.Item3; position++)
            {
                if (await actuator.GetPositionName(position) == value)
                {
                    await actuator.SetPosition(position);
                    return;
                }
            }
            throw new ArgumentException($"no position named {value}");
        default:
            throw new NotSupportedException(item.GetType().Name);
    }
}

try
{
    switch (args[2])
    {
        case "list":
            var words = args.Length > 3 ? args[3] : "";
            foreach (var (role, item) in objects.Where(entry => entry.Role.Contains(words)).OrderBy(entry => entry.Role))
            {
                Console.WriteLine($"{item.ObjectNumber}\t{role}\t{item.GetType().Name}");
            }
            return 0;
        case "get" when args.Length == 4:
            Console.WriteLine(await Read(Named(args[3])));
            return 0;
        case "set" when args.Length == 5:
            await Send(Named(args[3]), args[4]);
            Console.WriteLine(await Read(Named(args[3])));
            return 0;
        case "watch" when args.Length > 3:
            foreach (var role in args.Skip(3))
            {
                var item = Named(role);
                await device.Subscribe(new OcaEvent(item.ObjectNumber, new OcaEventID(1, 1)), async (_, _) => Console.WriteLine($"{role}\t{await Read(item)}"));
            }
            var closed = new TaskCompletionSource();
            device.OnClose += (_, _) => closed.TrySetResult();
            await closed.Task;
            return 0;
        case "verify":
            var failures = 0;
            foreach (var (role, item) in objects)
            {
                try
                {
                    await Read(item);
                }
                catch (Exception failure)
                {
                    failures++;
                    Console.Error.WriteLine($"{role}: {failure.Message}");
                }
            }
            Console.WriteLine($"{objects.Count} objects, {failures} failed");
            return failures == 0 ? 0 : 1;
        default:
            Console.Error.WriteLine(Usage);
            return 2;
    }
}
catch (Exception failure)
{
    Console.Error.WriteLine(failure.Message);
    return 1;
}
